use futures_channel::oneshot;
use futures_timer::Delay;
use futures_util::TryFutureExt;
use leptos::prelude::*;
use leptos::task::spawn_local;
use near_min_api::types::{
    AccountId, Action, ActionErrorKind, BlockHeightDelta, BlockReference, CryptoHash,
    DelegateAction, DepositCostFailureReason, Finality, HandlerError, InvalidTxError, NearToken,
    NonDelegateAction, RpcErrorKind, RpcRequestValidationErrorKind, RpcStatusError,
    RpcTransactionError, ServerError, SignedDelegateAction, SignedTransaction, Transaction,
    TransactionV0, TxExecutionError, TxExecutionStatus,
};
use near_min_api::{ExperimentalTxDetails, PendingTransaction, QueryFinality, RpcClient};
use rand::Rng;
use rand::rngs::OsRng;
use serde::Deserialize;
use std::collections::VecDeque;
use std::time::Duration;

use crate::contexts::accounts_context::Account;
use crate::contexts::config_context::{ConfigContext, LedgerMode};
use crate::contexts::network_context::Network;
use crate::contexts::tokens_context::{Token, TokenData, TokensContext};
use crate::utils::sign_nep366;

use super::accounts_context::AccountsContext;
use super::rpc_context::RpcContext;

#[derive(Clone, PartialEq, Debug)]
pub enum TransactionStage {
    Preparing,
    Publishing,
    Included,
    Doomslug,
    Finalized,
    Failed(String),
}

#[derive(Debug)]
pub enum TransactionType {
    NearTransaction {
        actions: Vec<Action>,
        receiver_id: AccountId,
        can_be_sponsored: bool,
    },
    SignDelegateAction {
        actions: Vec<Action>,
        receiver_id: AccountId,
        sender: Option<futures_channel::oneshot::Sender<Result<SignedDelegateAction, String>>>,
        ttl_blocks: Option<BlockHeightDelta>,
    },
}

enum TransactionResult<'a> {
    PendingTransaction(PendingTransaction<'a>),
    SignedDelegateAction,
}

impl<'a> TransactionResult<'a> {
    async fn wait_for(&self, status: TxExecutionStatus, timeout: Duration) -> Result<(), String> {
        match self {
            TransactionResult::PendingTransaction(tx) => tx
                .wait_for(status, timeout)
                .await
                .map_err(|e| format!("Failed to wait for transaction: {e}")),
            TransactionResult::SignedDelegateAction => Ok(()),
        }
    }

    async fn get_tx_details(&self) -> Result<ExperimentalTxDetails, String> {
        match self {
            TransactionResult::PendingTransaction(tx) => tx
                .EXPERIMENTAL_fetch_details()
                .await
                .map_err(|e| format!("Failed to fetch transaction details: {e}")),
            TransactionResult::SignedDelegateAction => {
                Err("Signed delegate action does not have details".to_string())
            }
        }
    }
}

impl TransactionType {
    fn clone_and_take(&mut self) -> Self {
        match self {
            TransactionType::NearTransaction {
                actions,
                receiver_id,
                can_be_sponsored,
            } => TransactionType::NearTransaction {
                actions: actions.clone(),
                receiver_id: receiver_id.clone(),
                can_be_sponsored: *can_be_sponsored,
            },
            TransactionType::SignDelegateAction {
                actions,
                receiver_id,
                sender,
                ttl_blocks,
            } => TransactionType::SignDelegateAction {
                actions: actions.clone(),
                receiver_id: receiver_id.clone(),
                sender: sender.take(),
                ttl_blocks: *ttl_blocks,
            },
        }
    }

    async fn execute<'a>(
        self,
        signer: Account,
        rpc_client: &'a RpcClient,
        accounts_context: AccountsContext,
        ledger_mode: impl Fn() -> LedgerMode,
        tokens: ReadSignal<Vec<TokenData>>,
        current_index_in_queue: usize,
    ) -> Result<TransactionResult<'a>, String> {
        match self {
            TransactionType::NearTransaction {
                actions,
                receiver_id,
                can_be_sponsored,
            } => {
                let access_key = match rpc_client
                    .get_access_key(
                        signer.account_id.clone(),
                        signer.secret_key.public_key(),
                        QueryFinality::Finality(Finality::None),
                    )
                    .await
                {
                    Ok(key) => key,
                    Err(e) => {
                        return Err(format!("Failed to get access key: {e}"));
                    }
                };

                let recent_block_header = match rpc_client
                    .block(BlockReference::Finality(Finality::Final))
                    .await
                {
                    Ok(block) => block.header,
                    Err(e) => {
                        // Should never happen unless all RPCs are unstable, so no
                        // need to handle this gracefully
                        return Err(format!("Failed to fetch block hash: {e}"));
                    }
                };

                let needs_to_be_sponsored = can_be_sponsored && {
                    let function_gas_cost =
                        NearToken::from_yoctonear(recent_block_header.gas_price).saturating_mul(
                            actions
                                .iter()
                                .map(|a| a.get_prepaid_gas())
                                .reduce(|a, b| a.saturating_add(b))
                                .unwrap_or_default()
                                .as_gas() as u128,
                        );
                    let max_estimated_gas_cost_for_transaction_and_actions =
                        "0.001 NEAR".parse::<NearToken>().unwrap();
                    let required_near_balance = function_gas_cost
                        .saturating_add(max_estimated_gas_cost_for_transaction_and_actions);
                    let mut near_balance = None;
                    for _ in 0..100 {
                        near_balance = tokens
                            .get_untracked()
                            .iter()
                            .find(|token| token.token.account_id == Token::Near)
                            .map(|token| NearToken::from_yoctonear(token.balance));
                        if near_balance.is_some() {
                            break;
                        }
                        Delay::new(Duration::from_millis(100)).await;
                    }
                    required_near_balance > near_balance.unwrap_or_default()
                };
                if needs_to_be_sponsored {
                    let delegate_action = DelegateAction {
                        sender_id: signer.account_id.clone(),
                        receiver_id: receiver_id.clone(),
                        actions: actions
                            .iter()
                            .map(|a| NonDelegateAction::try_from(a.clone()))
                            .collect::<Result<Vec<_>, _>>()
                            .map_err(|e| {
                                format!("Failed to convert action to non-delegate action: {e}")
                            })?,
                        nonce: access_key.nonce + 1,
                        max_block_height: recent_block_header.height + 100,
                        public_key: signer.secret_key.public_key(),
                    };
                    let Ok(signature) = sign_nep366(
                        signer.secret_key,
                        &delegate_action,
                        accounts_context,
                        ledger_mode,
                    )
                    .await
                    else {
                        return Err("User cancelled signing".to_string());
                    };
                    let signed = SignedDelegateAction {
                        delegate_action,
                        signature,
                    };

                    let account_creation_service_addr = match signer.network {
                        Network::Mainnet => {
                            dotenvy_macro::dotenv!("SHARED_ACCOUNT_CREATION_SERVICE_ADDR")
                        }
                        Network::Testnet => {
                            dotenvy_macro::dotenv!("SHARED_ACCOUNT_CREATION_SERVICE_ADDR")
                        }
                        Network::Localnet { .. } => {
                            return Err(
                                "Sponsored transactions on localnet are not supported".to_string()
                            );
                        }
                    };
                    let relayer_id = match signer.network {
                        Network::Mainnet => "mainnet",
                        Network::Testnet => "testnet",
                        Network::Localnet { .. } => unreachable!(),
                    };
                    let Ok(response) = reqwest::Client::new()
                        .post(format!(
                            "{account_creation_service_addr}/relay-signed-delegate-action"
                        ))
                        .header("x-relayer-id", relayer_id)
                        .json(&serde_json::json!({
                            "signed_delegate_action": signed,
                        }))
                        .send()
                        .await
                    else {
                        return Err("Failed to relay signed delegate action".to_string());
                    };

                    #[derive(Debug, Deserialize)]
                    struct RelaySignedDelegateActionResponse {
                        message: String,
                        transaction_hash: Option<CryptoHash>,
                    }

                    let Ok(response) = response.json::<RelaySignedDelegateActionResponse>().await
                    else {
                        return Err("Failed to parse relay response".to_string());
                    };

                    if let Some(tx_hash) = response.transaction_hash {
                        Ok(TransactionResult::PendingTransaction(
                            PendingTransaction::from_parts(rpc_client, tx_hash),
                        ))
                    } else {
                        Err(response.message)
                    }
                } else {
                    let tx = Transaction::V0(TransactionV0 {
                        signer_id: signer.account_id.clone(),
                        public_key: signer.secret_key.public_key(),
                        nonce: access_key.nonce + 1,
                        receiver_id: receiver_id.clone(),
                        block_hash: recent_block_header.hash,
                        actions: actions.clone(),
                    });
                    let bytes = borsh::to_vec(&tx).expect("Failed to serialize");
                    let Ok(signature) = signer
                        .secret_key
                        .hash_and_sign(&bytes, accounts_context, ledger_mode)
                        .await
                    else {
                        return Err("User cancelled signing".to_string());
                    };
                    let signed_tx = SignedTransaction::new(signature, tx);

                    match rpc_client.send_tx(signed_tx).await {
                        Ok(tx) => Ok(TransactionResult::PendingTransaction(tx)),
                        Err(e) => {
                            let error = format_tx_error(&e);
                            log::error!("Failed to send transaction: {error}");
                            Err(error)
                        }
                    }
                }
            }
            TransactionType::SignDelegateAction {
                actions,
                receiver_id,
                sender,
                ttl_blocks,
            } => {
                let ttl_blocks = ttl_blocks.unwrap_or(100);
                let access_key = match rpc_client
                    .get_access_key(
                        signer.account_id.clone(),
                        signer.secret_key.public_key(),
                        QueryFinality::Finality(Finality::None),
                    )
                    .await
                {
                    Ok(key) => key,
                    Err(e) => {
                        return Err(format!("Failed to get access key: {e}"));
                    }
                };

                let recent_block_header = match rpc_client
                    .block(BlockReference::Finality(Finality::Final))
                    .await
                {
                    Ok(block) => block.header,
                    Err(e) => {
                        // Should never happen unless all RPCs are unstable, so no
                        // need to handle this gracefully
                        return Err(format!("Failed to fetch block hash: {e}"));
                    }
                };

                let delegate_action = DelegateAction {
                    sender_id: signer.account_id.clone(),
                    receiver_id: receiver_id.clone(),
                    actions: actions
                        .iter()
                        .map(|a| NonDelegateAction::try_from(a.clone()))
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(|e| {
                            format!("Failed to convert action to non-delegate action: {e}")
                        })?,
                    nonce: access_key.nonce + 1 + current_index_in_queue as u64,
                    max_block_height: recent_block_header.height + ttl_blocks,
                    public_key: signer.secret_key.public_key(),
                };
                let Ok(signature) = sign_nep366(
                    signer.secret_key,
                    &delegate_action,
                    accounts_context,
                    ledger_mode,
                )
                .await
                else {
                    return Err("User cancelled signing".to_string());
                };
                let signed = SignedDelegateAction {
                    delegate_action,
                    signature,
                };
                let _ = sender
                    .expect("Sender should have been taken by this instance of TransactionType")
                    .send(Ok(signed));
                Ok(TransactionResult::SignedDelegateAction)
            }
        }
    }
}

fn format_tx_error(error: &near_min_api::Error) -> String {
    match error {
        near_min_api::Error::Reqwest(e) => format!("Failed to connect to RPC: {e}"),
        near_min_api::Error::JsonRpc(e) => match &e.error_struct {
            None => format!("RPC error with code {code}: {message}", code = e.code, message = e.message),
            Some(RpcErrorKind::HandlerError(handler_error)) => match handler_error {
                HandlerError::RpcQueryError(_) => unreachable!(),
                HandlerError::RpcReceiptError(_) => unreachable!(),
                HandlerError::RpcStatusError(status_error) => match status_error {
                    RpcStatusError::NodeIsSyncing => "RPC node is syncing".to_string(),
                    RpcStatusError::NoNewBlocks { elapsed } => format!("No blocks for {elapsed:?}"),
                    RpcStatusError::EpochOutOfBounds { epoch_id } => format!("Epoch Out Of Bounds {epoch_id:?}"),
                    RpcStatusError::InternalError { error_message } => format!("RPC node reached its limits: {error_message}"),
                },
                HandlerError::RpcTransactionError(tx_error) => match tx_error {
                    RpcTransactionError::InvalidTransaction {} => {
                        if let Some(data) = &e.data {
                            if let Ok(server_error) = serde_json::from_value::<ServerError>(data.clone()) {
                                match server_error {
                                    ServerError::Closed => "RPC is closed".to_string(),
                                    ServerError::Timeout => "RPC timeout".to_string(),
                                    ServerError::TxExecutionError(e) => match e {
                                        TxExecutionError::ActionError(action_error) => format!("Action error in action #{}: {}", action_error.index.map(|n| n.to_string()).unwrap_or("unknown".to_string()), match action_error.kind {
                                            ActionErrorKind::AccountAlreadyExists { account_id } =>
                                                format!("Cannot create account {account_id}, because it already exists"),
                                            ActionErrorKind::AccountDoesNotExist { account_id } =>
                                                format!("Account {account_id} doesn't exist"),
                                            ActionErrorKind::CreateAccountOnlyByRegistrar { account_id, registrar_account_id, predecessor_id } =>
                                                format!("Account {account_id} can only be created by {registrar_account_id}, not by {predecessor_id}"),
                                            ActionErrorKind::CreateAccountNotAllowed { account_id, predecessor_id } =>
                                                format!("Account {predecessor_id} cannot create account {account_id}"),
                                            ActionErrorKind::ActorNoPermission { account_id, actor_id } =>
                                                format!("Account {actor_id} has no permission to act on {account_id}"),
                                            ActionErrorKind::DeleteKeyDoesNotExist { account_id, public_key } =>
                                                format!("Cannot delete key {public_key} from account {account_id} - key doesn't exist"),
                                            ActionErrorKind::AddKeyAlreadyExists { account_id, public_key } =>
                                                format!("Cannot add key {public_key} to account {account_id} - key already exists"),
                                            ActionErrorKind::DeleteAccountStaking { account_id } =>
                                                format!("Cannot delete account {account_id} because it is staking"),
                                            ActionErrorKind::LackBalanceForState { account_id, amount } =>
                                                format!("Account {account_id} needs {amount} more yoctoNEAR to cover storage"),
                                            ActionErrorKind::TriesToUnstake { account_id } =>
                                                format!("Account {account_id} is trying to unstake but isn't staking"),
                                            ActionErrorKind::TriesToStake { account_id, stake, locked, balance } =>
                                                format!("Account {account_id} cannot stake {stake} - has {locked} staked and {balance} balance"),
                                            ActionErrorKind::InsufficientStake { account_id, stake, minimum_stake } =>
                                                format!("Account {account_id} tried to stake {stake} but minimum stake is {minimum_stake}"),
                                            ActionErrorKind::FunctionCallError(e) =>
                                                format!("Function call error: {e:?}"),
                                            ActionErrorKind::NewReceiptValidationError(e) =>
                                                format!("Receipt validation error: {e}"),
                                            ActionErrorKind::OnlyImplicitAccountCreationAllowed { account_id } =>
                                                format!("Cannot explicitly create account {account_id} - only implicit creation allowed"),
                                            ActionErrorKind::DeleteAccountWithLargeState { account_id } =>
                                                format!("Cannot delete account {account_id} - state is too large"),
                                            ActionErrorKind::DelegateActionInvalidSignature =>
                                                "Invalid delegate action signature".to_string(),
                                            ActionErrorKind::DelegateActionSenderDoesNotMatchTxReceiver { sender_id, receiver_id } =>
                                                format!("Delegate action sender {sender_id} doesn't match transaction receiver {receiver_id}"),
                                            ActionErrorKind::DelegateActionExpired =>
                                                "Delegate action has expired".to_string(),
                                            ActionErrorKind::DelegateActionAccessKeyError(e) =>
                                                format!("Delegate action access key error: {e}"),
                                            ActionErrorKind::DelegateActionInvalidNonce { delegate_nonce, ak_nonce } =>
                                                format!("Invalid delegate action nonce {delegate_nonce} - must be greater than {ak_nonce}"),
                                            ActionErrorKind::DelegateActionNonceTooLarge { delegate_nonce, upper_bound } =>
                                                format!("Delegate action nonce {delegate_nonce} is too large - must be less than {upper_bound}"),
                                            ActionErrorKind::GlobalContractDoesNotExist { identifier } =>
                                                format!("Global contract not found: {identifier:?}"),
                                            ActionErrorKind::GasKeyDoesNotExist { account_id, public_key } =>
                                                format!("Gas key {public_key} does not exist for account {account_id}"),
                                            ActionErrorKind::InsufficientGasKeyBalance { account_id, public_key, balance, required } =>
                                                format!("Gas key {public_key} for account {account_id} has insufficient balance: {balance} available, {required} required"),
                                            ActionErrorKind::GasKeyBalanceTooHigh { account_id, public_key, balance } => {
                                                if let Some(pk) = public_key {
                                                    format!("Gas key {pk} for account {account_id} has balance {balance} which is too high to burn on deletion")
                                                } else {
                                                    format!("Account {account_id} has total gas key balance {balance} which is too high to burn on deletion")
                                                }
                                            }
                                            ActionErrorKind::DelegateActionInvalidNonceIndex { nonce_index, num_nonces } =>
                                                format!("Delegate action nonce index {nonce_index} must be smaller than the gas key nonce count {num_nonces}"),
                                            ActionErrorKind::TotalPromiseInputSizeExceeded { size, limit } =>
                                                format!("The combined size of the receipt's promise inputs {size} exceeds the limit {limit}"),
                                            ActionErrorKind::ReceiptStorageProofSizeExceeded { limit } =>
                                                format!("Receipt exceeded the storage proof size limit of {limit} bytes"),
                                            ActionErrorKind::MalformedUniversalStateInit =>
                                                "Universal account state init is malformed".to_string(),
                                            ActionErrorKind::AccountNotInitialized { account_id } =>
                                                format!("Account {account_id} is not initialized yet"),
                                            ActionErrorKind::ReservedMethodName { method_name } =>
                                                format!("Method {method_name} is reserved for external contract calls"),
                                            ActionErrorKind::TotalNumberOfGasKeyNoncesRemovedExceeded { number_of_nonces, limit } =>
                                                format!("Receipt removed {number_of_nonces} gas key nonces but at most {limit} is allowed"),
                                        }),
                                        TxExecutionError::InvalidTxError(e) => match e {
                                            InvalidTxError::InvalidAccessKeyError(access_key_error) =>
                                                format!("Access key error: {access_key_error}"),
                                            InvalidTxError::InvalidSignerId { signer_id } =>
                                                format!("Invalid signer account ID: {signer_id}"),
                                            InvalidTxError::SignerDoesNotExist { signer_id } =>
                                                format!("Signer account {signer_id} does not exist"),
                                            InvalidTxError::InvalidNonce { tx_nonce, ak_nonce } =>
                                                format!("Invalid nonce {tx_nonce} - must be greater than {ak_nonce}"),
                                            InvalidTxError::NonceTooLarge { tx_nonce, upper_bound } =>
                                                format!("Nonce {tx_nonce} is too large - must be less than {upper_bound}"),
                                            InvalidTxError::InvalidReceiverId { receiver_id } =>
                                                format!("Invalid receiver account ID: {receiver_id}"),
                                            InvalidTxError::InvalidSignature =>
                                                "Invalid transaction signature".to_string(),
                                            InvalidTxError::NotEnoughBalance { signer_id, balance, cost } =>
                                                format!("Not enough balance: {signer_id} has {balance} but needs {cost}{is_difference_small}", is_difference_small = if cost.checked_sub(balance).expect("Invalid NotEnoughBalance error received from RPC, unable to display the error") < NearToken::from_millinear(1) { " (difference is less than 0.001 NEAR)" } else { "" }),
                                            InvalidTxError::LackBalanceForState { signer_id, amount } =>
                                                format!("Account {signer_id} needs {amount} more to cover state"),
                                            InvalidTxError::CostOverflow =>
                                                "Transaction cost overflow".to_string(),
                                            InvalidTxError::InvalidChain =>
                                                "Invalid chain - transaction was created for a different chain".to_string(),
                                            InvalidTxError::Expired =>
                                                "Transaction expired".to_string(),
                                            InvalidTxError::ActionsValidation(e) =>
                                                format!("Actions validation error: {e}"),
                                            InvalidTxError::TransactionSizeExceeded { size, limit } =>
                                                format!("Transaction size {size} exceeds limit {limit}"),
                                            InvalidTxError::InvalidTransactionVersion =>
                                                "Invalid transaction version".to_string(),
                                            InvalidTxError::StorageError(e) =>
                                                format!("Storage error: {e}"),
                                            InvalidTxError::ShardCongested { shard_id, congestion_level: _ } =>
                                                format!("Shard {shard_id} is congested"),
                                            InvalidTxError::ShardStuck { shard_id, missed_chunks: _ } =>
                                                format!("Shard {shard_id} is stuck"),
                                            InvalidTxError::InvalidNonceIndex { tx_nonce_index, num_nonces } =>
                                                format!("Invalid nonce index {tx_nonce_index:?} for key with {num_nonces} nonces"),
                                            InvalidTxError::NotEnoughGasKeyBalance { signer_id, balance, cost } =>
                                                format!("Gas key for {signer_id} does not have enough balance {balance} for gas cost {cost}"),
                                            InvalidTxError::NotEnoughBalanceForDeposit { signer_id, balance, cost, reason } =>
                                                match reason {
                                                    DepositCostFailureReason::NotEnoughBalance =>
                                                        format!("Sender {signer_id} does not have enough balance ({balance}) to cover deposit cost ({cost})"),
                                                    DepositCostFailureReason::LackBalanceForState =>
                                                        format!("Sender {signer_id} would not have enough balance for storage after covering deposit (required {cost} more)"),
                                                },
                                            InvalidTxError::ContractNotFound { contract_id } =>
                                                format!("Account {contract_id} does not have a contract"),
                                            InvalidTxError::ExternalCallChunkShareReached { .. } =>
                                                "External contract calls reached their share of the block's limits, try again later".to_string(),
                                        },
                                    },
                                }
                            } else {
                                "An error happened during transaction execution".to_string()
                            }
                        } else {
                            "An error happened during transaction execution".to_string()
                        }
                    },
                    RpcTransactionError::DoesNotTrackShard => "RPC node doesn't track this shard. The RPC is probably not working properly".to_string(),
                    RpcTransactionError::RequestRouted { transaction_hash } =>
                        format!("Transaction with hash {transaction_hash} was routed"),
                    RpcTransactionError::UnknownTransaction { requested_transaction_hash } =>
                        format!("Transaction {requested_transaction_hash} doesn't exist"),
                    RpcTransactionError::InternalError { debug_info } => format!("RPC node reached its limits: {debug_info}"),
                    RpcTransactionError::TimeoutError(_) => "Timeout".to_string(),
                },
                HandlerError::RpcBlockError(_) => unreachable!(),
                HandlerError::RpcValidatorError(_) => unreachable!(),
                HandlerError::RpcLightClientProofError(_) => unreachable!(),
                HandlerError::Other(value) => format!("Other handler error: {value}"),
            },
            Some(RpcErrorKind::RequestValidationError(validation_error)) => match validation_error {
                RpcRequestValidationErrorKind::MethodNotFound { method_name } =>
                    format!("Method not found: {method_name}"),
                RpcRequestValidationErrorKind::ParseError { error_message } =>
                    format!("Parse error: {error_message}"),
            },
            Some(RpcErrorKind::InternalError(error)) => format!("Internal error: {error}"),
        },
        near_min_api::Error::JsonRpcDeserialization(e, res) => format!("Failed to parse JSON RPC response: {e}\n\nResponse: {}", serde_json::to_string_pretty(&res).unwrap()),
        near_min_api::Error::NoRpcUrls => "RPC configuration error: No working RPCs found. Please add more RPCs in settings".to_string(),
        near_min_api::Error::OtherQueryError(s) => format!("Unhandled execution error: {s}"),
    }
}

#[derive(Debug)]
pub struct EnqueuedTransaction {
    pub id: u128,
    pub description: String,
    pub stage: TransactionStage,
    pub signer_id: AccountId,
    pub transaction_type: TransactionType,
    /// None if the transaction has been taken
    details_tx: Option<oneshot::Sender<Result<ExperimentalTxDetails, String>>>,
    /// Receives the hash as soon as the transaction is sent, before it executes
    hash_tx: Option<oneshot::Sender<CryptoHash>>,
    queue_id: u128,
}

impl EnqueuedTransaction {
    pub fn create(
        description: String,
        signer_id: AccountId,
        receiver_id: AccountId,
        actions: Vec<Action>,
        can_be_sponsored: bool,
    ) -> (
        oneshot::Receiver<Result<ExperimentalTxDetails, String>>,
        Self,
    ) {
        let (details_tx, details_rx) = oneshot::channel();
        (
            details_rx,
            Self {
                id: OsRng.r#gen(),
                description,
                stage: TransactionStage::Preparing,
                signer_id,
                transaction_type: TransactionType::NearTransaction {
                    actions,
                    receiver_id,
                    can_be_sponsored,
                },
                queue_id: OsRng.r#gen(),
                details_tx: Some(details_tx),
                hash_tx: None,
            },
        )
    }

    pub fn create_with_type(
        description: String,
        signer_id: AccountId,
        transaction_type: TransactionType,
    ) -> (
        oneshot::Receiver<Result<ExperimentalTxDetails, String>>,
        Self,
    ) {
        let (details_tx, details_rx) = oneshot::channel();
        (
            details_rx,
            Self {
                id: OsRng.r#gen(),
                description,
                stage: TransactionStage::Preparing,
                signer_id,
                transaction_type,
                queue_id: OsRng.r#gen(),
                details_tx: Some(details_tx),
                hash_tx: None,
            },
        )
    }

    pub fn in_same_queue_as(self, other: &Self) -> Self {
        Self {
            queue_id: other.queue_id,
            ..self
        }
    }

    pub fn with_hash_notification(self) -> (oneshot::Receiver<CryptoHash>, Self) {
        let (hash_tx, hash_rx) = oneshot::channel();
        (
            hash_rx,
            Self {
                hash_tx: Some(hash_tx),
                ..self
            },
        )
    }

    fn clone_and_take(&mut self) -> Self {
        let tx = match self.details_tx.take() {
            Some(details_tx) => details_tx,
            _ => {
                panic!("Transaction has already been taken");
            }
        };
        Self {
            id: self.id,
            description: self.description.clone(),
            stage: self.stage.clone(),
            signer_id: self.signer_id.clone(),
            transaction_type: self.transaction_type.clone_and_take(),
            details_tx: Some(tx),
            hash_tx: self.hash_tx.take(),
            queue_id: self.queue_id,
        }
    }
}

#[derive(Clone, Copy)]
pub struct TransactionQueueContext {
    pub queue: ReadSignal<VecDeque<EnqueuedTransaction>>,
    pub add_transaction: WriteSignal<Vec<EnqueuedTransaction>>,
    pub current_index: ReadSignal<usize>,
    pub overlay_mode: RwSignal<OverlayMode>,
    pub signing_tx_id: RwSignal<Option<u128>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OverlayMode {
    Modal,
    Background,
}

pub fn provide_transaction_queue_context() {
    let (queue, set_queue) = signal::<VecDeque<EnqueuedTransaction>>(VecDeque::new());
    let (transactions, set_transactions) = signal::<Vec<EnqueuedTransaction>>(Vec::new());
    let (is_processing, set_is_processing) = signal(false);
    let (current_index, set_current_index) = signal(0);
    let rpc_client = expect_context::<RpcContext>();
    let accounts_context = expect_context::<AccountsContext>();
    let ConfigContext { config, .. } = expect_context::<ConfigContext>();
    let signing_tx_id = RwSignal::new(None);
    let TokensContext { tokens, .. } = expect_context::<TokensContext>();

    // Worker effect that processes the queue
    Effect::new(move |_| {
        queue.track();
        if !is_processing.get() {
            log::info!(
                "Processing transaction at index {}: {:?}",
                current_index.get_untracked(),
                queue.read_untracked().get(current_index.get())
            );
            log::info!("Queue: {:?}", *queue.read_untracked());
            let mut queue_mut = set_queue.write_untracked();
            match queue_mut
                .get_mut(current_index.get())
                .filter(|tx| tx.stage == TransactionStage::Preparing)
                .map(|tx| tx.clone_and_take())
            {
                Some(transaction) => {
                    set_is_processing.set(true);
                    let tx_current_index = current_index.get();
                    let current_queue_id = transaction.queue_id;
                    let rpc_client = rpc_client.client.get();
                    let Some(account) = accounts_context
                        .accounts
                        .get_untracked()
                        .accounts
                        .iter()
                        .find(|account| account.account_id == transaction.signer_id)
                        .cloned()
                    else {
                        log::error!("Account not found: {}", transaction.signer_id);
                        set_queue.update(|q| {
                            q[tx_current_index].stage =
                                TransactionStage::Failed("Account not found".into())
                        });
                        set_is_processing.set(false);
                        return;
                    };

                    spawn_local(async move {
                        log::info!("Transaction started: {}", transaction.description);
                        set_queue
                            .update(|q| q[tx_current_index].stage = TransactionStage::Publishing);
                        signing_tx_id.set(Some(transaction.id));
                        let pending_tx = match transaction
                            .transaction_type
                            .execute(
                                account,
                                &rpc_client,
                                accounts_context,
                                move || config.get_untracked().ledger_mode,
                                tokens,
                                tx_current_index,
                            )
                            .await
                        {
                            Ok(tx) => tx,
                            Err(error) => {
                                signing_tx_id.set(None);
                                set_queue.update(|q| {
                                    q[tx_current_index].stage = TransactionStage::Failed(error.clone());
                                    for tx in q.iter_mut() {
                                        if tx.stage == TransactionStage::Preparing && tx.queue_id == current_queue_id {
                                            tx.stage = TransactionStage::Failed("Cancelled because of previous transaction failure".into());
                                            tx.details_tx.take().expect("Transaction details sender should have not been taken until previous transaction in queue is near-final").send(Err(error.clone())).ok();
                                        }
                                    }
                                    transaction.details_tx.expect("Transaction details sender should have been taken by this task").send(Err(error.clone())).ok();
                                });
                                set_current_index.update(|i| *i += 1);
                                Delay::new(Duration::from_secs(5)).await;
                                set_queue.update(|q| {
                                    let prev_len = q.len();
                                    q.retain(|tx| tx.queue_id != current_queue_id);
                                    set_current_index
                                        .update(|i| *i = i.saturating_sub(prev_len - q.len()));
                                });
                                set_is_processing.set(false);
                                return;
                            }
                        };

                        signing_tx_id.set(None);
                        set_queue
                            .update(|q| q[tx_current_index].stage = TransactionStage::Included);
                        if let TransactionResult::PendingTransaction(tx) = &pending_tx
                            && let Some(hash_tx) = transaction.hash_tx
                        {
                            hash_tx.send(tx.hash()).ok();
                        }

                        match pending_tx
                            .wait_for(
                                TxExecutionStatus::ExecutedOptimistic,
                                Duration::from_millis(60000),
                            )
                            .and_then(|_| pending_tx.get_tx_details())
                            .await
                        {
                            Ok(details) => {
                                set_queue.update(|q| {
                                    q[tx_current_index].stage = TransactionStage::Doomslug
                                });
                                transaction
                                    .details_tx
                                    .expect(
                                        "Transaction details sender should have been taken by this task",
                                    )
                                    .send(Ok(details))
                                    .ok();
                            }
                            Err(e) => {
                                if matches!(pending_tx, TransactionResult::SignedDelegateAction) {
                                    // get_tx_details is supposed to return an error because it hasn't been sent yet
                                    set_is_processing.set(false);
                                    set_current_index.update(|i| *i += 1);
                                    return;
                                }
                                let error = format!("Transaction failed to execute: {e}");
                                log::error!("{error}");
                                set_queue.update(|q| {
                                    q[tx_current_index].stage = TransactionStage::Failed(error);
                                    for tx in q.iter_mut() {
                                        if tx.stage == TransactionStage::Preparing && tx.queue_id == current_queue_id {
                                            tx.stage = TransactionStage::Failed("Cancelled because of previous transaction failure".into());
                                            tx.details_tx.take().expect("Transaction details sender should have not been taken until previous transaction in queue is near-final").send(Err(e.to_string())).ok();
                                        }
                                    }
                                    transaction.details_tx.expect("Transaction details sender should have been taken by this task").send(Err(e.to_string())).ok();
                                });
                                set_is_processing.set(false);
                                set_current_index.update(|i| *i += 1);
                                return;
                            }
                        }

                        set_current_index.update(|i| *i += 1);
                        set_is_processing.set(false);
                        if tx_current_index < queue.read_untracked().len() - 1 {
                            match pending_tx
                                .wait_for(TxExecutionStatus::Final, Duration::from_millis(10000))
                                .await
                            {
                                Ok(_) => {
                                    set_queue.update(|q| {
                                        if let Some(transaction) = q.get_mut(tx_current_index)
                                            && transaction.queue_id == current_queue_id
                                        {
                                            transaction.stage = TransactionStage::Finalized;
                                        }
                                    });
                                    log::info!(
                                        "Transaction completed: {}",
                                        transaction.description
                                    );
                                }
                                Err(e) => {
                                    // Should never happen unless 33% of total NEAR Protocol stake
                                    // is down or something is wrong with all RPCs
                                    let error = format!("Transaction failed to finalize: {e}");
                                    log::error!("{error}");
                                    set_queue.update(|q| {
                                        q[tx_current_index].stage = TransactionStage::Failed(error)
                                    });
                                }
                            }
                        } else {
                            set_timeout(
                                move || {
                                    if queue.read_untracked().len() == tx_current_index + 1 {
                                        set_queue.update(|q| {
                                            log::info!("Clearing queue: reached end of queue");
                                            q.clear();
                                        });
                                        set_current_index.set(0);
                                    }
                                },
                                Duration::from_millis(200),
                            );
                        }
                    });
                }
                _ => {
                    if current_index.get() < queue_mut.len() {
                        set_current_index.update(|i| *i += 1);
                    } else {
                        let had_error = queue_mut
                            .get(current_index.get().saturating_sub(1))
                            .map(|tx| matches!(tx.stage, TransactionStage::Failed(_)))
                            .unwrap_or(false);
                        set_timeout(
                            move || {
                                if queue.read_untracked().len() < current_index.get_untracked() + 1
                                    && !queue.read_untracked().is_empty()
                                {
                                    set_queue.update(|q| {
                                        log::info!(
                                            "Clearing queue: next transaction was not found"
                                        );
                                        q.clear();
                                    });
                                    set_current_index.set(0);
                                }
                            },
                            if had_error {
                                Duration::from_millis(5000)
                            } else {
                                Duration::from_millis(200)
                            },
                        );
                    }
                }
            }
        }
    });

    // Add new transactions to the queue
    Effect::new(move |_| {
        transactions.track();
        let mut txs_to_add = Vec::new();
        set_transactions.maybe_update(|t| {
            if !t.is_empty() {
                std::mem::swap(t, &mut txs_to_add);
                true
            } else {
                false
            }
        });
        if !txs_to_add.is_empty() {
            set_queue.update(|q| {
                q.extend(txs_to_add);
            });
        }
    });

    provide_context(TransactionQueueContext {
        queue,
        add_transaction: set_transactions,
        current_index,
        overlay_mode: RwSignal::new(OverlayMode::Modal),
        signing_tx_id,
    });
}
