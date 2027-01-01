use std::time::Duration;

use crate::components::account_selector::{
    AccountCreateParent, AccountCreateRecoveryMethod, ModalState,
};
use crate::components::danger_confirm_input::DangerConfirmInput;
use crate::components::derivation_path_input::DerivationPathInput;
use crate::contexts::{
    account_selector_context::AccountSelectorContext,
    accounts_context::{Account, AccountsContext, SecretKeyHolder, format_ledger_error},
    config_context::{ConfigContext, LedgerMode},
    modal_context::ModalContext,
    network_context::{Network, NetworkContext},
    rpc_context::RpcContext,
    security_log_context::{SecurityLogEvent, add_security_log, delete_security_logs_for_account},
    transaction_queue_context::{EnqueuedTransaction, TransactionQueueContext},
};
use crate::translations::TranslationKey;
use crate::utils::{
    get_full_public_keys_data, intents_remove_public_key_batches, is_message_from_this_window,
    is_same_key_type, serialize_to_js_value,
};
use chrono::NaiveDate;
use leptos::{prelude::*, task::spawn_local};
use leptos_icons::*;
use leptos_use::{use_event_listener, use_window};
use near_min_api::types::AccountId;
use near_min_api::types::near_crypto::{KeyType, PublicKeyHandle};
use near_min_api::{
    QueryFinality,
    types::{
        AccessKey, AccessKeyPermission, AccessKeyPermissionView, Action, AddKeyAction, CryptoHash,
        DeleteKeyAction, ExecutionStatusView, Finality, FunctionCallAction,
        GlobalContractIdentifier, NearGas, NearToken, UseGlobalContractAction,
    },
};
use serde::{Deserialize, Serialize};
use serde_wasm_bindgen;

/// Sorted from newest to oldest
const SMART_WALLET_VERSIONS: &[(CryptoHash, NaiveDate, &[TranslationKey])] = &[
    (
        CryptoHash(
            bs58::decode::<&[u8]>(b"5VSWnrNQZ2EVGeEAmxiJY64G2KPSd2AqTQf6EFSZreCK")
                .into_array_const_unwrap::<32>(),
        ),
        NaiveDate::from_ymd_opt(2025, 5, 31).unwrap(),
        &[TranslationKey::PagesSettingsAccountSmartWalletChangelogEnableRecovery],
    ),
    (
        CryptoHash(
            bs58::decode::<&[u8]>(b"7jPVdfNmttfJm3FMvGsxxYgjjKAxR4Zot9XRv1YrWxYd")
                .into_array_const_unwrap::<32>(),
        ),
        NaiveDate::from_ymd_opt(2025, 5, 30).unwrap(),
        &[TranslationKey::PagesSettingsAccountSmartWalletChangelogReduceStorage],
    ),
    (
        CryptoHash(
            bs58::decode::<&[u8]>(b"Cznw3ewddP9KxNshCCAcNsVkBeJYAAvkT4qcpvva3Bh2")
                .into_array_const_unwrap::<32>(),
        ),
        NaiveDate::from_ymd_opt(2025, 5, 29).unwrap(),
        &[TranslationKey::PagesSettingsAccountSmartWalletChangelogInitialRelease],
    ),
];
const CURRENT_SMART_WALLET_VERSION: CryptoHash = SMART_WALLET_VERSIONS[0].0;

// There used to be an option to recover accounts with a Ethereum / Solana signature, but now it's removed.
#[allow(dead_code)]
const RECOVERY_ADDED_VERSION: CryptoHash = CryptoHash(
    bs58::decode::<&[u8]>(b"Cznw3ewddP9KxNshCCAcNsVkBeJYAAvkT4qcpvva3Bh2")
        .into_array_const_unwrap::<32>(),
);
const MIGRATIONS_ADDED_VERSION: CryptoHash = CryptoHash(
    bs58::decode::<&[u8]>(b"7jPVdfNmttfJm3FMvGsxxYgjjKAxR4Zot9XRv1YrWxYd")
        .into_array_const_unwrap::<32>(),
);

const BETTEAR_BOT_ACCOUNT_SUFFIX: &str = ".user.intear.near";
const BETTEAR_BOT_PUBLIC_KEY: &str = "ml-dsa-65:KvdwL4CgwiW6arha3aBz4RTvGJ8NvR4HQgjVwznyR785PMPsGG4t5Byg8FhC8n9pHWXQC8KrvBLNxppAh3wGGBnoHgyR8q4eP7AehPqQ68M6We5VBtoUF9NuhRXihxe9c4MJXY3Jbs6Aju8tbWEvyUpfpXoKgcK474Hw4FRKsfPDEo9fCYqJqtW6XRi1QfxVmQsigiLhgFrqfwvf9rJJS52AmKSNJa5NMBjG5tEnGTgtzmkWqExp4TeG27oTFECDR3dHbRbJmF8eoUdBdMENVjsVJpU8hKRPouqrJnxtRnJq81hvZ1ab7evuqge3VJeNMfxWEwPpk1CJJRKXfXZwus1uuytdcQbHo5Ji8jbS3aqvzLdNhKbRp4jaJVMjmyeRTT28FTVA5yBWE36LpycpcaNTFnbMBEWFXrhQukzziuoz83RfCAhXFxWLxbnzDjTg37ku5B1WiZ3eXn3cfWeqdh3dfr4xEhGxCKB1hB2FobhgFmMv5gK1ihDcDVW4cByBkHgge8JXwgeazHoRtzKUQmhbq7tSuppB84y7Dyhxwu1ZLQYQ3wc1abmf2PdFL8eKqHsUazK9AvQb5eeNcCWr636QPf6dW53imyMAgqaLxgVfkSumjp9UBAkCsrBUygRFuvMs79zUHg1DPH261HkYB6uqg3kzsRn46cqmPUbxCHW1VdsKCZ5tKHNrGnctmn5vda3kQ1Qw9gUg3qKKocrZXBWu8FYzvQASvFYBFfvTiAhYcTqcoiYyfpRNLLNw612sYTTdrqbVdanFVeLfppK8AyM6uqjPZoq6JHHDaUhNdpisHofVeJpjkd9vHGcZ7hjCebtBuckrwi3Jy2daUyAWKKn2VN9Pjy87iZHm3CKRdJnHzhCDsuoh5hKAqSpxaSesb1KLv3oyDx5j4CaUEQ6J1K9EF1cZzoLPhsyteMTbuewqBPGJeR32YmzQUNSAZpx6j4DzE7R7fGtzstTtTW9iugfQy3tAeijzL65tYcyeaKmdAPvtEyZz5TEcPpP89gAWhgHTUFvEesQ7CpM5AcunGXu7q11yzX96EuWH1D6X6we4AquN61RMt9yVgZyQr4UfCxpr2E34udPD1QFna4u2ARtnwHd2kopTYihcv3PGXvj8TLkk4WmzZYimntcrtq65JpoC5Zx9cEPenbwHGkGNxhE8EYkw8QG9cqvp2DrsniXpJUxpEmGMFZfgrLMm2ttPHXA6zwPnbyDgQrMSm6k1psypKTnYE61tz34FG1t9yerKjd4cfhccXnyKNjsiKUfFcxCkLmmVgtbAn5P6unDFcfedCJCdvKGJNNc2hoGDRtEGrd2KMc9cZUALBXweA7wEVkzKzBEdKyAQzPyYHiZeBdmcRTc1W1pyWBp8Rwf23FauxfcRu9nbyQesDzdiZM2bB3jTCiSp5CnSsQxJsiKH6wCjUcNPADFcHfghnjqYLiuTWKHPq6EVc3cEfianjjVBbdHfuGQwwwUDPpASzNGZLC2stwbxmsbcvijkNVwUEB4pm4pVPcqgFVTXqCAwT4UE1jkz4aqGsCZsNmH9NJEJnPv69ZrpscA8EQsr9ZPRKuY5ks5yJ1YX2fqvtkWQdx1xkrZaDm6CNRy6t11n73fLJy8nUxsu7sDfa59zHnqGR8zYncvGiRrfGYLow6MxWd6PzbrtFEoAj4VrsW9BE2FbTzPFfWC9NZ39hpPw3MHK1uUyep9PSWa6eKQD1U4kj15U9bcFPG52fmZzzsNoBPv2APqcATx2y8WfNL7mWFsxNQduETzzcePWcZPLEtMX3zKiSQhST5QqA9ECxjcE4kfWfMmZH31X3TptbZ4MgeSCmKWCiyms45hNtDdBqGZmPrsGkH9gWyfSqSWhC8T2YSYBUfGuypXngCiMr54rm2KH2BdYbvPGcdJ7wwyQvmY67XE4F1CoD27rVRxsCKXofJ7agxGgNsf1dSuvgmcfKALg6q6h3sftN1ZtSSarXCzcEGqTFTBH4nqy5G3t92CuMjjdbRYjm89ek6EZE6yw1yrXVxTVGdWPUud2Avxj42s9tZWzTdTYXGjJxSmnCYAAeSaeqfoykyne4LCKqJ9E5XWi7q5qstFhxVJJzGhcLXkN6nDCeqQrnQ11nzYqszYV6SqvcwQMiDasUiKe8Rj3LL6A7gjE7AchXSLsSAwA7y1GQanKdQom3JwyrENEtSRkWLA2RJpbBuVkNSXmtGVaEZeLqjDpXVeCXqjwzb7Esq55KRMFNYzNLN5EvqRXjAZ98QCLdYY17hG2sg6M89EBhfV68c1ANPSLAWjtYNtwNbFP8u6bJm3FbxqbofBSELQRZ2Pw2dBzVoqup46GSfXgjHRzWwVuJM4iW6tRdvzuCoWAeeDJVsYi1FENaYmHSMN9EPWb8gCwwnfbqE7k9fZoRVJdVuAd4gFsgtxbqRgPUvXP2mUzpfrxbp3LdRtTCDntHEXnMPqZSKagEaJYrCjbRimjhyLZNk8f6BTBRZffggQmdmeYYV2aEuHnoLf1FsSe5dptxQ3w4GRrVEfjWUKszX5DfdNsebhKUwtWUwsEXM1NyakWRFGmXLeJe9KbGPqH6FPSN5Tqg7Pg6hUc9aLsr2hFbgRvyFUmtQw7Y7jrJtmXTJdTXy3N2bQAqQHyh5yckkt8igXBSNvV3HEat5z3AE6HXA";

fn supports_feature(
    current_version: CryptoHash,
    feature_introduced_in_version: CryptoHash,
) -> bool {
    let current_index = SMART_WALLET_VERSIONS
        .iter()
        .position(|(hash, _, _)| *hash == current_version);
    let feature_index = SMART_WALLET_VERSIONS
        .iter()
        .position(|(hash, _, _)| *hash == feature_introduced_in_version);

    match (current_index, feature_index) {
        (Some(current), Some(feature)) => current <= feature,
        _ => false,
    }
}

#[derive(Deserialize, Debug)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum JsWalletResponse {
    LedgerConnected,
    LedgerPublicKey {
        path: String,
        key: Vec<u8>,
    },
    LedgerConnectError {
        error: serde_json::Value,
    },
    LedgerGetPublicKeyError {
        error: serde_json::Value,
    },
    LedgerSignature {
        path: String,
        signature: Vec<u8>,
        id: u32,
    },
    LedgerSignError {
        error: serde_json::Value,
    },
}

#[derive(Serialize, Debug)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum JsWalletRequest {
    LedgerConnect {
        mode: LedgerMode,
    },
    LedgerGetPublicKey {
        path: String,
        mode: LedgerMode,
    },
    #[serde(rename_all = "camelCase")]
    LedgerSign {
        path: String,
        message_to_sign: Vec<u8>,
        id: u32,
        mode: LedgerMode,
    },
    ChatwootOpen {
        account_id: AccountId,
    },
}

#[component]
fn TerminateSessionsModal(
    is_ledger_account: impl Fn() -> bool + Copy + Send + Sync + 'static,
    terminate_sessions: impl Fn(()) + Copy + Send + Sync + 'static,
    new_mnemonic: ReadSignal<Option<(KeyType, String)>>,
    set_new_mnemonic: WriteSignal<Option<(KeyType, String)>>,
    copied_to_clipboard: ReadSignal<bool>,
    set_copied_to_clipboard: WriteSignal<bool>,
    is_confirmed: ReadSignal<bool>,
    set_is_confirmed: WriteSignal<bool>,
    terminating_sessions: ReadSignal<bool>,
    has_terminate_error: ReadSignal<bool>,
    generate_new_mnemonic: impl Fn(KeyType) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let ModalContext { modal } = expect_context::<ModalContext>();

    let close_modal = move || {
        modal.set(None);
        set_is_confirmed(false);
        set_new_mnemonic(None);
        set_copied_to_clipboard(false);
    };

    let is_key_type_selected = move |key_type: KeyType| {
        new_mnemonic
            .get()
            .is_some_and(|(selected_key_type, _)| is_same_key_type(selected_key_type, key_type))
    };

    let select_key_type = move |key_type: KeyType| {
        let Some((_, phrase)) = new_mnemonic.get_untracked() else {
            return;
        };
        if phrase.split_whitespace().count() == intear_seed_phrase::generated_word_count(key_type) {
            set_new_mnemonic(Some((key_type, phrase)));
        } else {
            generate_new_mnemonic(key_type);
        }
    };

    view! {
        <div
            class="fixed inset-0 bg-neutral-950/60 backdrop-blur-[2px] lg:rounded-3xl z-10"
            on:click=move |_| close_modal()
        >
            <div class="absolute inset-0 flex items-center justify-center">
                <div
                    class="bg-neutral-950 p-8 rounded-xl w-full max-w-md border border-red-500/20 max-h-[90vh] overflow-y-auto"
                    on:click=|ev| ev.stop_propagation()
                >
                    <h3 class="text-xl font-semibold mb-4 text-white">
                        {move || {
                            TranslationKey::PagesSettingsAccountTerminateModalTitle.format(&[])
                        }}
                    </h3>
                    <div class="text-neutral-400 mb-6 space-y-4">
                        {move || {
                            if is_ledger_account() {
                                view! {
                                    <div class="space-y-4">
                                        <p>
                                            {move || {
                                                TranslationKey::PagesSettingsAccountTerminateBodyLedgerRemoveKeys
                                                    .format(&[])
                                            }}
                                        </p>
                                    </div>
                                }
                                    .into_any()
                            } else {
                                view! {
                                    <div class="space-y-4">
                                        <p>
                                            {move || {
                                                TranslationKey::PagesSettingsAccountTerminateBodyLogOutOtherWallets
                                                    .format(&[])
                                            }}
                                        </p>
                                        <p>
                                            {move || {
                                                let stops_working = view! {
                                                    <span class="text-yellow-400 font-bold">
                                                        {move || {
                                                            TranslationKey::PagesSettingsAccountEmphasisSeedStopsWorking
                                                                .format(&[])
                                                        }}
                                                    </span>
                                                }
                                                    .into_any();
                                                let new_phrase = view! {
                                                    <span class="text-yellow-400 font-bold">
                                                        {move || {
                                                            TranslationKey::PagesSettingsAccountEmphasisNew.format(&[])
                                                        }}
                                                    </span>
                                                }
                                                    .into_any();
                                                TranslationKey::PagesSettingsAccountTerminateBodySeedPhraseWarning
                                                    .format_view(
                                                        vec![
                                                            ("stops_working", stops_working),
                                                            ("new_phrase", new_phrase),
                                                        ],
                                                    )
                                            }}
                                        </p>
                                    </div>
                                }
                                    .into_any()
                            }
                        }}
                    </div>

                    <Show when=move || { new_mnemonic.get().is_some() && !is_ledger_account() }>
                        <div class="bg-neutral-900 rounded-lg p-4 mb-6 border border-neutral-700">
                            <div class="mb-4">
                                <div class="text-sm font-medium text-neutral-300 mb-2">
                                    {move || {
                                        TranslationKey::PagesSettingsAccountKeyTypeHeading.format(&[])
                                    }}
                                </div>
                                <div class="space-y-2">
                                    {[
                                        (
                                            KeyType::ED25519,
                                            TranslationKey::PagesSettingsAccountKeyTypeEd25519Label,
                                            TranslationKey::PagesSettingsAccountKeyTypeEd25519Description,
                                            true,
                                        ),
                                        (
                                            KeyType::SECP256K1,
                                            TranslationKey::PagesSettingsAccountKeyTypeSecp256k1Label,
                                            TranslationKey::PagesSettingsAccountKeyTypeSecp256k1Description,
                                            false,
                                        ),
                                        (
                                            KeyType::MLDSA65,
                                            TranslationKey::PagesSettingsAccountKeyTypeMldsa65Label,
                                            TranslationKey::PagesSettingsAccountKeyTypeMldsa65Description,
                                            false,
                                        ),
                                    ]
                                        .into_iter()
                                        .map(|(key_type, label, description, recommended)| {
                                            view! {
                                                <button
                                                    type="button"
                                                    class="w-full text-left p-2.5 rounded-lg border transition-all duration-200 cursor-pointer"
                                                    style=move || {
                                                        if is_key_type_selected(key_type) {
                                                            "border-color: rgb(96 165 250); background-color: rgb(59 130 246 / 0.1);"
                                                        } else {
                                                            "border-color: rgb(64 64 64); background-color: rgb(38 38 38);"
                                                        }
                                                    }
                                                    on:click=move |_| select_key_type(key_type)
                                                >
                                                    <div class="flex items-start gap-2.5">
                                                        <div
                                                            class="mt-0.5 w-4 h-4 rounded-full border-2 shrink-0 flex items-center justify-center"
                                                            style=move || {
                                                                if is_key_type_selected(key_type) {
                                                                    "border-color: rgb(96 165 250);"
                                                                } else {
                                                                    "border-color: rgb(115 115 115);"
                                                                }
                                                            }
                                                        >
                                                            <Show when=move || is_key_type_selected(key_type)>
                                                                <div class="w-2 h-2 rounded-full bg-blue-400"></div>
                                                            </Show>
                                                        </div>
                                                        <div class="min-w-0">
                                                            <div class="flex items-center gap-2 flex-wrap">
                                                                <span class="text-sm font-medium text-white font-mono">
                                                                    {move || label.format(&[])}
                                                                </span>
                                                                {if recommended {
                                                                    view! {
                                                                        <span class="text-[10px] uppercase tracking-wide px-1.5 py-0.5 rounded bg-green-500/20 text-green-400 font-medium">
                                                                            {move || {
                                                                                TranslationKey::PagesSettingsAccountKeyTypeRecommendedBadge
                                                                                    .format(&[])
                                                                            }}
                                                                        </span>
                                                                    }
                                                                        .into_any()
                                                                } else {
                                                                    ().into_any()
                                                                }}
                                                            </div>
                                                            <p class="text-xs text-neutral-400 mt-1 leading-relaxed">
                                                                {move || description.format(&[])}
                                                            </p>
                                                        </div>
                                                    </div>
                                                </button>
                                            }
                                        })
                                        .collect::<Vec<_>>()}
                                </div>
                            </div>
                            <div class="flex items-center justify-between mb-3">
                                <h4 class="text-lg font-medium text-white">
                                    {move || {
                                        TranslationKey::PagesSettingsAccountNewSeedPhraseHeading
                                            .format(&[])
                                    }}
                                </h4>
                                <div class="flex gap-2">
                                    <button
                                        class="p-2 rounded-lg bg-neutral-800 hover:bg-neutral-700 text-neutral-300 hover:text-white transition-colors cursor-pointer"
                                        style:color=move || {
                                            if copied_to_clipboard.get() { "#22c55e" } else { "" }
                                        }
                                        on:click=move |_| {
                                            if let Some(mnemonic) = new_mnemonic.get() {
                                                let _ = window()
                                                    .navigator()
                                                    .clipboard()
                                                    .write_text(&mnemonic.1);
                                                set_copied_to_clipboard(true);
                                                set_timeout(
                                                    move || set_copied_to_clipboard(false),
                                                    Duration::from_secs(2),
                                                );
                                            }
                                        }
                                        title=move || {
                                            if copied_to_clipboard.get() {
                                                TranslationKey::PagesSettingsAccountButtonCopied.format(&[])
                                            } else {
                                                TranslationKey::PagesSettingsAccountCopySeedPhraseTooltip
                                                    .format(&[])
                                            }
                                        }
                                    >
                                        <Show when=move || !copied_to_clipboard.get()>
                                            <Icon icon=icondata::LuCopy width="16" height="16" />
                                        </Show>
                                        <Show when=move || copied_to_clipboard.get()>
                                            <Icon icon=icondata::LuCheck width="16" height="16" />
                                        </Show>
                                    </button>
                                    <button
                                        class="p-2 rounded-lg bg-neutral-800 hover:bg-neutral-700 text-neutral-300 hover:text-white transition-colors cursor-pointer"
                                        on:click=move |_| {
                                            if let Some((key_type, _)) = new_mnemonic.get_untracked() {
                                                generate_new_mnemonic(key_type);
                                            }
                                        }
                                        title=TranslationKey::PagesSettingsAccountGenerateSeedPhraseTooltip
                                            .format(&[])
                                    >
                                        <Icon icon=icondata::LuRefreshCw width="16" height="16" />
                                    </button>
                                </div>
                            </div>
                            <div class="grid grid-cols-3 gap-2 text-sm">
                                {move || {
                                    if let Some((_, mnemonic)) = new_mnemonic.get() {
                                        mnemonic
                                            .split_whitespace()
                                            .map(str::to_string)
                                            .enumerate()
                                            .map(|(i, word)| {
                                                view! {
                                                    <div class="flex items-center gap-2 p-2 bg-neutral-800 rounded">
                                                        <span class="text-neutral-500 text-xs w-4">
                                                            {format!("{}.", i + 1)}
                                                        </span>
                                                        <span class="text-white font-mono">{word}</span>
                                                    </div>
                                                }
                                            })
                                            .collect::<Vec<_>>()
                                    } else {
                                        vec![]
                                    }
                                }}
                            </div>
                            <div class="mt-3 text-xs text-yellow-400">
                                <Icon
                                    icon=icondata::LuTriangleAlert
                                    width="14"
                                    height="14"
                                    attr:class="inline mr-1"
                                />
                                {move || {
                                    TranslationKey::PagesSettingsAccountSaveNewSeedPhraseWarning
                                        .format(&[])
                                }}
                            </div>
                        </div>
                    </Show>

                    <DangerConfirmInput
                        set_is_confirmed=set_is_confirmed
                        warning_title=Signal::derive(move || {
                            TranslationKey::PagesSettingsAccountDangerConfirmTitle.format(&[])
                        })
                        warning_message=Signal::derive(move || {
                            if is_ledger_account() {
                                TranslationKey::PagesSettingsAccountDangerConfirmLedgerOnly
                                    .format(&[])
                            } else {
                                TranslationKey::PagesSettingsAccountDangerConfirmDeviceOnly
                                    .format(&[])
                            }
                        })
                        attr:class="mb-4"
                    />

                    <Show when=has_terminate_error>
                        <div class="p-4 bg-red-950/30 border border-red-700/30 rounded-lg mb-4">
                            <div class="flex items-center gap-2 text-red-400">
                                <Icon icon=icondata::LuTriangleAlert width="20" height="20" />
                                <span class="font-medium">
                                    {move || {
                                        TranslationKey::PagesSettingsAccountLedgerErrorHeading
                                            .format(&[])
                                    }}
                                </span>
                            </div>
                            <p class="text-red-300 text-sm mt-2">
                                {move || {
                                    TranslationKey::PagesSettingsAccountErrCannotRemoveMldsa65Key
                                        .format(&[])
                                }}
                            </p>
                        </div>
                    </Show>

                    <div class="flex gap-3">
                        <button
                            class="flex-1 text-white rounded-xl px-4 py-3 transition-all duration-200 font-medium shadow-lg relative overflow-hidden bg-neutral-800 hover:bg-neutral-700 cursor-pointer"
                            on:click=move |_| close_modal()
                        >
                            {move || TranslationKey::PagesSettingsAccountButtonCancel.format(&[])}
                        </button>
                        <button
                            class="flex-1 text-white rounded-xl px-4 py-3 transition-all duration-200 font-medium shadow-lg relative overflow-hidden bg-red-500 hover:bg-red-600 disabled:bg-red-500/50 disabled:cursor-not-allowed cursor-pointer"
                            disabled=move || { terminating_sessions.get() || !is_confirmed.get() }
                            on:click=move |_| {
                                terminate_sessions(());
                            }
                        >
                            {move || TranslationKey::PagesSettingsAccountButtonConfirm.format(&[])}
                        </button>
                    </div>
                </div>
            </div>
        </div>
    }
}

#[component]
fn LogoutModal(account_id: AccountId, accounts_context: AccountsContext) -> impl IntoView {
    let ModalContext { modal } = expect_context::<ModalContext>();
    let (is_confirmed, set_is_confirmed) = signal(false);
    let (is_logging_out, set_is_logging_out) = signal(false);
    let (logout_error, set_logout_error) = signal(false);

    let account_id_for_expected_text = account_id.clone();
    let account_id_for_label = account_id.clone();
    let account_id_for_placeholder = account_id.clone();
    let account_id_for_logout = account_id.clone();

    let close_modal = move || {
        if !is_logging_out.get_untracked() {
            modal.set(None);
        }
    };

    view! {
        <div
            class="fixed inset-0 bg-neutral-950/60 backdrop-blur-[2px] lg:rounded-3xl z-10"
            on:click=move |_| close_modal()
        >
            <div class="absolute inset-0 flex items-center justify-center">
                <div
                    class="bg-neutral-950 p-8 rounded-xl w-full max-w-md border border-red-500/20 max-h-[90vh] overflow-y-auto"
                    on:click=|ev| ev.stop_propagation()
                >
                    <h3 class="text-xl font-semibold mb-4 text-white">
                        {move || TranslationKey::PagesSettingsAccountLogoutModalTitle.format(&[])}
                    </h3>

                    <DangerConfirmInput
                        set_is_confirmed=set_is_confirmed
                        case_insensitive=true
                        expected_text=Signal::derive(move || {
                            TranslationKey::PagesSettingsAccountLogoutConfirmationText
                                .format(&[("account_id", account_id_for_expected_text.as_str())])
                        })
                        label_text=Signal::derive(move || {
                            let confirmation =
                                TranslationKey::PagesSettingsAccountLogoutConfirmationText
                                    .format(&[("account_id", account_id_for_label.as_str())]);
                            TranslationKey::PagesSettingsAccountLogoutConfirmationLabel
                                .format(&[("confirmation", &confirmation)])
                        })
                        placeholder_text=Signal::derive(move || {
                            TranslationKey::PagesSettingsAccountLogoutConfirmationText
                                .format(&[("account_id", account_id_for_placeholder.as_str())])
                        })
                        warning_title=Signal::derive(move || {
                            TranslationKey::PagesSettingsAccountLogoutWarningTitle.format(&[])
                        })
                        warning_message=Signal::derive(move || {
                            TranslationKey::PagesSettingsAccountLogoutWarningMessage.format(&[])
                        })
                        attr:class="mb-4"
                    />

                    <Show when=move || logout_error.get()>
                        <div class="p-4 bg-red-950/30 border border-red-700/30 rounded-lg mb-4 text-red-300 text-sm">
                            {move || TranslationKey::PagesSettingsAccountLogoutError.format(&[])}
                        </div>
                    </Show>

                    <div class="flex gap-3">
                        <button
                            class="flex-1 text-white rounded-xl px-4 py-3 transition-all duration-200 font-medium bg-neutral-800 hover:bg-neutral-700 disabled:opacity-50 cursor-pointer disabled:cursor-not-allowed"
                            disabled=move || is_logging_out.get()
                            on:click=move |_| close_modal()
                        >
                            {move || TranslationKey::PagesSettingsAccountButtonCancel.format(&[])}
                        </button>
                        <button
                            class="flex-1 text-white rounded-xl px-4 py-3 transition-all duration-200 font-medium bg-red-500 hover:bg-red-600 disabled:bg-red-500/50 disabled:cursor-not-allowed cursor-pointer"
                            disabled=move || !is_confirmed.get() || is_logging_out.get()
                            on:click=move |_| {
                                set_is_logging_out.set(true);
                                set_logout_error.set(false);
                                let account_id = account_id_for_logout.clone();
                                spawn_local(async move {
                                    if let Err(error) = delete_security_logs_for_account(account_id.clone()).await {
                                        log::error!(
                                            "Failed to delete security logs for {account_id}: {error}"
                                        );
                                        set_logout_error.set(true);
                                        set_is_logging_out.set(false);
                                        return;
                                    }

                                    accounts_context.set_accounts.update(|accounts| {
                                        accounts.accounts.retain(|account| account.account_id != account_id);
                                        if accounts.selected_account_id.as_ref() == Some(&account_id) {
                                            accounts.selected_account_id = None;
                                        }
                                    });
                                    modal.set(None);
                                });
                            }
                        >
                            <Show
                                when=move || !is_logging_out.get()
                                fallback=move || TranslationKey::PagesSettingsAccountLoggingOut.format(&[])
                            >
                                {move || TranslationKey::PagesSettingsAccountLogoutButton.format(&[])}
                            </Show>
                        </button>
                    </div>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn AccountSettings() -> impl IntoView {
    let accounts_context = expect_context::<AccountsContext>();
    let (show_secrets, set_show_secrets) = signal(false);
    let rpc_context = expect_context::<RpcContext>();
    let NetworkContext { network } = expect_context::<NetworkContext>();
    let TransactionQueueContext {
        add_transaction, ..
    } = expect_context::<TransactionQueueContext>();
    let account_selector_context = expect_context::<AccountSelectorContext>();

    let (bettear_bot_change_in_progress, set_bettear_bot_change_in_progress) = signal(false);

    let (ledger_connection_in_progress, set_ledger_connection_in_progress) = signal(false);
    let (ledger_connected, set_ledger_connected) = signal(false);
    let (ledger_getting_public_key, set_ledger_getting_public_key) = signal(false);
    let (ledger_error, set_ledger_error) = signal::<Option<String>>(None);

    let (ledger_input_hd_path_input, set_ledger_hd_path_input) =
        signal("44'/397'/0'/0'/1'".to_string());
    let (ledger_current_key_data, set_ledger_current_key_data) =
        signal::<Option<(String, near_min_api::types::near_crypto::PublicKey)>>(None);

    let (ledger_account_number, set_ledger_account_number) = signal(0u32);
    let (ledger_change_number, set_ledger_change_number) = signal(0u32);
    let (ledger_address_number, set_ledger_address_number) = signal(1u32);

    let (is_confirmed, set_is_confirmed) = signal(false);
    let (new_mnemonic, set_new_mnemonic) = signal::<Option<(KeyType, String)>>(None);
    let (copied_to_clipboard, set_copied_to_clipboard) = signal(false);
    let (ledger_is_only_key, set_ledger_is_only_key) = signal(false);
    let (checking_keys, set_checking_keys) = signal(false);
    let (terminating_sessions, set_terminating_sessions) = signal(false);
    let (has_terminate_error, set_has_terminate_error) = signal(false);
    let (migrating_to_nep649, set_migrating_to_nep649) = signal(false);
    let (has_migration_error, set_has_migration_error) = signal(false);
    let ModalContext { modal } = expect_context::<ModalContext>();
    let config_context = expect_context::<ConfigContext>();

    let on_path_change = move || {
        set_ledger_current_key_data.set(None);
        set_ledger_error.set(None);
    };

    Effect::new(move || {
        let path = format!(
            "44'/397'/{}'/{}'/{}'",
            ledger_account_number.get(),
            ledger_change_number.get(),
            ledger_address_number.get()
        );
        set_ledger_hd_path_input.set(path);
    });

    let request_ledger_connection = move || {
        if ledger_connection_in_progress.get_untracked() || ledger_connected.get_untracked() {
            return;
        }
        set_ledger_connection_in_progress(true);
        set_ledger_error.set(None);
        let ledger_mode = config_context.config.get_untracked().ledger_mode;
        let request = JsWalletRequest::LedgerConnect { mode: ledger_mode };
        match serialize_to_js_value(&request) {
            Ok(js_value) => {
                let origin = window()
                    .location()
                    .origin()
                    .unwrap_or_else(|_| "*".to_string());
                if window().post_message(&js_value, &origin).is_err() {
                    set_ledger_error.set(Some(
                        TranslationKey::PagesSettingsAccountErrLedgerConnectPostMessage.format(&[]),
                    ));
                    set_ledger_connection_in_progress(false);
                }
            }
            _ => {
                set_ledger_error.set(Some(
                    TranslationKey::PagesSettingsAccountErrLedgerConnectSerialize.format(&[]),
                ));
                set_ledger_connection_in_progress(false);
            }
        }
    };

    let show_secrets_memo = Memo::new(move |_| show_secrets.get());
    Effect::new(move || {
        if show_secrets_memo.get() {
            add_security_log(
                SecurityLogEvent::ShownSecrets,
                accounts_context
                    .accounts
                    .get_untracked()
                    .selected_account_id
                    .unwrap(),
                accounts_context,
            );
        }
    });

    let (copied_seed, set_copied_seed) = signal(false);
    let (copied_key, set_copied_key) = signal(false);
    let copy_seed = move |_| {
        if let Some(account) = accounts_context.accounts.get().accounts.iter().find(|acc| {
            acc.account_id == accounts_context.accounts.get().selected_account_id.unwrap()
        }) && let Some(seed_phrase) = &account.seed_phrase
        {
            let _ = window().navigator().clipboard().write_text(seed_phrase);
            set_copied_seed(true);
            set_timeout(move || set_copied_seed(false), Duration::from_millis(2000));
        }
    };
    let copy_key = move |_| {
        if let Some(account) = accounts_context.accounts.get().accounts.iter().find(|acc| {
            acc.account_id == accounts_context.accounts.get().selected_account_id.unwrap()
        }) {
            match &account.secret_key {
                SecretKeyHolder::SecretKey(secret_key) => {
                    let _ = window()
                        .navigator()
                        .clipboard()
                        .write_text(&secret_key.to_string());
                    set_copied_key(true);
                    set_timeout(move || set_copied_key(false), Duration::from_millis(2000));
                }
                SecretKeyHolder::Ledger { .. } => {
                    // Don't copy anything for Ledger accounts
                }
            }
        }
    };

    let smart_wallet_version = LocalResource::new(move || {
        let rpc_client = rpc_context.client.get();
        let selected_account_id = accounts_context.accounts.get().selected_account_id;
        async move {
            let Some(selected_account_id) = selected_account_id else {
                // Don't display an error, this error can happen while the page is just loading,
                // and will be fixed once the accounts are loaded
                return Err("".to_string());
            };
            match rpc_client
                .view_account(selected_account_id, QueryFinality::Finality(Finality::None))
                .await
            {
                Ok(account) => {
                    if account.code_hash != Default::default() {
                        return Err(
                            TranslationKey::PagesSettingsAccountErrSmartWalletNoContractFeatures
                                .format(&[]),
                        );
                    }
                    if let Some(global_contract_hash) = account.global_contract_hash {
                        if let Some(version) = SMART_WALLET_VERSIONS
                            .iter()
                            .find(|(hash, _, _)| *hash == global_contract_hash)
                        {
                            Ok(Some(version))
                        } else {
                            Err(
                                TranslationKey::PagesSettingsAccountErrSmartWalletGlobalContractFeatures
                                    .format(&[]),
                            )
                        }
                    } else {
                        Ok(None)
                    }
                }
                _ => {
                    log::error!("Failed to fetch account");
                    Err(TranslationKey::PagesSettingsAccountErrFetchAccount.format(&[]))
                }
            }
        }
    });

    let bettear_bot_key_status = LocalResource::new(move || {
        let rpc_client = rpc_context.client.get();
        let selected_account_id = accounts_context.accounts.get().selected_account_id;
        async move {
            let Some(selected_account_id) = selected_account_id else {
                return false;
            };

            if !selected_account_id
                .as_str()
                .ends_with(BETTEAR_BOT_ACCOUNT_SUFFIX)
            {
                return false;
            }

            rpc_client
                .get_access_key(
                    selected_account_id.clone(),
                    BETTEAR_BOT_PUBLIC_KEY.parse().unwrap(),
                    QueryFinality::Finality(Finality::None),
                )
                .await
                .is_ok()
        }
    });

    // Message listener for wallet communication (from JS)
    let _ = use_event_listener(
        use_window(),
        leptos::ev::message,
        move |event: web_sys::MessageEvent| {
            if !is_message_from_this_window(&event) {
                return;
            }
            log::info!(
                "Message: {:?}",
                serde_json::to_string(
                    &serde_wasm_bindgen::from_value::<serde_json::Value>(event.data()).unwrap()
                )
                .unwrap()
            );
            log::info!(
                "Deserialization: {:?}",
                serde_wasm_bindgen::from_value::<JsWalletResponse>(event.data())
            );

            if let Ok(data) = serde_wasm_bindgen::from_value::<JsWalletResponse>(event.data()) {
                match data {
                    JsWalletResponse::LedgerConnected => {
                        set_ledger_connection_in_progress(false);
                        set_ledger_connected(true);
                        set_ledger_error.set(None);
                    }
                    JsWalletResponse::LedgerPublicKey { path, key } => {
                        set_ledger_getting_public_key(false);

                        if path != ledger_input_hd_path_input.get_untracked() {
                            return;
                        }

                        if key.len() == 32 {
                            let bs58_key = bs58::encode(&key).into_string();
                            let public_key_str = format!("ed25519:{}", bs58_key);
                            if let Ok(public_key) = public_key_str
                                .parse::<near_min_api::types::near_crypto::PublicKey>(
                            ) {
                                set_ledger_current_key_data(Some((
                                    path.clone(),
                                    public_key.clone(),
                                )));
                                set_ledger_error.set(None);
                            } else {
                                set_ledger_error.set(Some(
                                    TranslationKey::PagesSettingsAccountErrParsePublicKeyFromLedger
                                        .format(&[]),
                                ));
                            }
                        } else {
                            set_ledger_error.set(Some(
                                TranslationKey::PagesSettingsAccountErrInvalidLedgerPublicKeyLength
                                    .format(&[]),
                            ));
                        }
                    }
                    JsWalletResponse::LedgerConnectError { error } => {
                        set_ledger_connection_in_progress(false);
                        set_ledger_connected(false);
                        set_ledger_error.set(Some(format_ledger_error(&error)));
                    }
                    JsWalletResponse::LedgerGetPublicKeyError { error } => {
                        set_ledger_getting_public_key(false);
                        set_ledger_error.set(Some(format_ledger_error(&error)));
                    }
                    _ => {}
                }
            }
        },
    );

    let terminate_sessions = move |_| {
        let Some(account_id) = accounts_context.accounts.get().selected_account_id else {
            log::error!("No account selected");
            return;
        };

        set_terminating_sessions(true);
        set_has_terminate_error(false);

        let account = accounts_context
            .accounts
            .get_untracked()
            .accounts
            .into_iter()
            .find(|acc| acc.account_id == account_id)
            .expect("Account not found");
        let is_ledger = matches!(account.secret_key, SecretKeyHolder::Ledger { .. });

        let Some((key_type, phrase)) = new_mnemonic.get_untracked() else {
            set_terminating_sessions(false);
            return;
        };

        let rpc_client = rpc_context.client.get();
        spawn_local(async move {
            let keys = match rpc_client
                .view_access_key_list(account_id.clone(), QueryFinality::Finality(Finality::Final))
                .await
            {
                Ok(keys) => keys,
                Err(e) => {
                    log::error!("Error fetching access key list: {e:?}");
                    set_terminating_sessions(false);
                    return;
                }
            };

            let current_public_key = account.secret_key.public_key();
            let current_public_key_handle = PublicKeyHandle::from(&current_public_key);

            let Some(keys) =
                get_full_public_keys_data(keys.keys, &current_public_key, &network.get_untracked())
                    .await
            else {
                set_has_terminate_error(true);
                set_terminating_sessions(false);
                return;
            };

            let mut delete_actions = Vec::new();

            for (key, public_key) in keys {
                if matches!(
                    key.access_key.permission,
                    AccessKeyPermissionView::FullAccess
                ) {
                    // For Ledger accounts, keep the current key, delete all others
                    // For non-Ledger accounts, delete all keys (will add new one later)
                    if !is_ledger || key.public_key != current_public_key_handle {
                        delete_actions
                            .push(Action::DeleteKey(Box::new(DeleteKeyAction { public_key })));
                    }
                }
            }

            let mut actions = delete_actions;

            let intents_transactions = intents_remove_public_key_batches(
                &rpc_client,
                &account_id,
                &network.get_untracked(),
            )
            .await;

            if is_ledger {
                // For Ledger accounts, just remove other keys, keep current one
                add_security_log(
                    SecurityLogEvent::TerminatedOtherSessionsLedger {
                        account_id: account_id.clone(),
                        removed_key_count: actions.len(),
                        kept_public_key: current_public_key.clone(),
                    },
                    account_id.clone(),
                    accounts_context,
                );
            } else {
                let secret_key =
                    intear_seed_phrase::secret_key_from_phrase(&phrase, key_type).unwrap();
                let public_key = secret_key.public_key();

                let add_action = Action::AddKey(Box::new(AddKeyAction {
                    access_key: AccessKey {
                        nonce: 0,
                        permission: AccessKeyPermission::FullAccess,
                    },
                    public_key: public_key.clone(),
                }));

                actions.push(add_action);

                add_security_log(
                    SecurityLogEvent::TerminatedOtherSessions {
                        account_id: account_id.clone(),
                        new_secret_key: secret_key.clone(),
                        new_public_key: public_key.clone(),
                        removed_keys: serde_json::to_string(&actions).unwrap(),
                        previous_secret_key: account.secret_key.clone(),
                    },
                    account_id.clone(),
                    accounts_context,
                );
            }

            accounts_context.set_accounts.update(|accounts| {
                accounts
                    .accounts
                    .iter_mut()
                    .find(|acc| acc.account_id == account_id)
                    .unwrap()
                    .protect_key_rotation();
            });
            let (details_receiver, replace_key_transaction) = EnqueuedTransaction::create(
                TranslationKey::MiscTransactionTerminateOtherSessions.format(&[]),
                account_id.clone(),
                account_id.clone(),
                actions,
                true,
            );
            if let Some(intents_transactions) = intents_transactions {
                let intents_transactions = intents_transactions
                    .into_iter()
                    .map(|intents_actions| {
                        let (_intents_details_receiver, intents_transaction) =
                            EnqueuedTransaction::create(
                                TranslationKey::MiscTransactionRemoveIntentsKeys.format(&[]),
                                account_id.clone(),
                                "intents.near".parse().unwrap(),
                                intents_actions,
                                true,
                            );

                        intents_transaction.in_same_queue_as(&replace_key_transaction)
                    })
                    .collect::<Vec<_>>();
                add_transaction.update(|queue| {
                    queue.extend(
                        intents_transactions
                            .into_iter()
                            .chain(std::iter::once(replace_key_transaction)),
                    )
                });
            } else {
                add_transaction.update(|queue| queue.push(replace_key_transaction));
            }

            modal.set(None);
            set_is_confirmed(false);
            set_new_mnemonic(None);
            set_copied_to_clipboard(false);

            let res = details_receiver.await;
            if matches!(res, Ok(Ok(_))) && !is_ledger {
                let secret_key =
                    intear_seed_phrase::secret_key_from_phrase(&phrase, key_type).unwrap();
                accounts_context.set_accounts.update(|accounts| {
                    for acc in accounts.accounts.iter_mut() {
                        if acc.account_id == account_id {
                            acc.secret_key = SecretKeyHolder::SecretKey(secret_key.clone());
                            acc.seed_phrase = Some(phrase.clone());
                        }
                    }
                });
            }
            set_timeout(
                move || set_terminating_sessions(false),
                Duration::from_secs(2),
            );
        });
    };

    let generate_new_mnemonic = move |key_type: KeyType| {
        let (phrase, _) = intear_seed_phrase::generate(key_type).unwrap();
        set_new_mnemonic(Some((key_type, phrase)));
        set_copied_to_clipboard(false);
    };

    let migrate_to_nep649 = move |account: Account, seed_phrase: String| {
        let new_secret_key =
            intear_seed_phrase::secret_key_from_phrase(&seed_phrase, KeyType::MLDSA65).unwrap();
        let account_id = account.account_id;
        let actions = vec![
            Action::DeleteKey(Box::new(DeleteKeyAction {
                public_key: account.secret_key.public_key(),
            })),
            Action::AddKey(Box::new(AddKeyAction {
                access_key: AccessKey {
                    nonce: 0,
                    permission: AccessKeyPermission::FullAccess,
                },
                public_key: new_secret_key.public_key(),
            })),
        ];

        set_migrating_to_nep649(true);
        set_has_migration_error(false);
        add_security_log(
            SecurityLogEvent::MigratingToNep649 {
                new_secret_key: new_secret_key.clone(),
                previous_secret_key: account.secret_key,
            },
            account_id.clone(),
            accounts_context,
        );
        accounts_context.set_accounts.update(|accounts| {
            accounts
                .accounts
                .iter_mut()
                .find(|acc| acc.account_id == account_id)
                .unwrap()
                .protect_key_rotation();
        });
        let (details_receiver, transaction) = EnqueuedTransaction::create(
            TranslationKey::MiscTransactionMigrateToNep649.format(&[]),
            account_id.clone(),
            account_id.clone(),
            actions,
            true,
        );
        add_transaction.update(|queue| queue.push(transaction));

        spawn_local(async move {
            let is_migrated = match details_receiver.await {
                Ok(Ok(details)) => details.final_execution_outcome.is_some_and(|outcome| {
                    !outcome
                        .final_outcome
                        .receipts_outcome
                        .iter()
                        .any(|receipt| {
                            matches!(receipt.outcome.status, ExecutionStatusView::Failure(_))
                        })
                }),
                _ => false,
            };
            if is_migrated {
                accounts_context.set_accounts.update(|accounts| {
                    for acc in accounts.accounts.iter_mut() {
                        if acc.account_id == account_id {
                            acc.secret_key = SecretKeyHolder::SecretKey(new_secret_key.clone());
                        }
                    }
                });
            } else {
                set_has_migration_error(true);
            }
            set_migrating_to_nep649(false);
        });
    };

    let is_ledger_account = move || {
        let accs = accounts_context.accounts.get();
        if let Some(selected_id) = &accs.selected_account_id
            && let Some(account) = accs.accounts.iter().find(|a| &a.account_id == selected_id)
        {
            return matches!(account.secret_key, SecretKeyHolder::Ledger { .. });
        }
        false
    };

    let check_ledger_keys = move || {
        if !is_ledger_account() {
            set_ledger_is_only_key(false);
            return;
        }

        let Some(account_id) = accounts_context.accounts.get().selected_account_id else {
            return;
        };

        let account = accounts_context
            .accounts
            .get()
            .accounts
            .into_iter()
            .find(|acc| acc.account_id == account_id)
            .expect("Account not found");

        let current_public_key = account.secret_key.public_key();
        let rpc_client = rpc_context.client.get();

        set_checking_keys(true);
        spawn_local(async move {
            match rpc_client
                .view_access_key_list(account_id, QueryFinality::Finality(Finality::Final))
                .await
            {
                Ok(keys) => {
                    let full_access_keys: Vec<_> = keys
                        .keys
                        .into_iter()
                        .filter(|key| {
                            matches!(
                                key.access_key.permission,
                                AccessKeyPermissionView::FullAccess
                            )
                        })
                        .collect();

                    // Check if there's only one full access key and it's the current Ledger key
                    let is_only_key = full_access_keys.len() == 1
                        && full_access_keys[0].public_key
                            == PublicKeyHandle::from(&current_public_key);

                    set_ledger_is_only_key(is_only_key);
                }
                Err(err) => {
                    log::error!("Failed to fetch access key list: {}", err);
                    set_ledger_is_only_key(false);
                }
            }
            set_checking_keys(false);
        });
    };

    // Check ledger keys when account changes
    Effect::new(move || {
        accounts_context.accounts.track();
        check_ledger_keys();
    });

    view! {
        <div class="flex flex-col gap-4 p-4">
            <div class="text-xl font-semibold">
                {move || TranslationKey::PagesSettingsAccountPageTitle.format(&[])}
            </div>

            // Export to Other Wallets section
            <div class="flex flex-col gap-4">
                <div class="flex flex-col gap-2">
                    <div class="text-lg font-medium">
                        {move || {
                            TranslationKey::PagesSettingsAccountSectionExportHeading.format(&[])
                        }}
                    </div>
                    <div class="text-sm text-neutral-400">
                        {move || {
                            let security_warning = view! {
                                <span class="text-red-400">
                                    {move || {
                                        TranslationKey::PagesSettingsAccountExportSecurityWarning
                                            .format(&[])
                                    }}
                                </span>
                            }
                                .into_any();
                            TranslationKey::PagesSettingsAccountExportIntro
                                .format_view(vec![("security_warning", security_warning)])
                        }}
                    </div>
                </div>

                <div class="flex flex-col gap-2">
                    <button
                        on:click=move |_| set_show_secrets.update(|v| *v = !*v)
                        class="flex items-center justify-between cursor-pointer p-4 rounded-lg bg-neutral-900 hover:bg-neutral-800 transition-colors"
                    >
                        <div class="flex items-center gap-3">
                            <Icon icon=icondata::LuKeyRound width="20" height="20" />
                            <span>
                                {move || {
                                    TranslationKey::PagesSettingsAccountExportChevronLabel
                                        .format(&[])
                                }}
                            </span>
                        </div>
                        <Show when=move || show_secrets.get()>
                            <Icon icon=icondata::LuEyeOff width="20" height="20" />
                        </Show>
                        <Show when=move || !show_secrets.get()>
                            <Icon icon=icondata::LuEye width="20" height="20" />
                        </Show>
                    </button>

                    <Show when=move || {
                        show_secrets.get()
                    }>
                        {move || {
                            match accounts_context
                                .accounts
                                .get()
                                .selected_account_id
                                .as_ref()
                                .and_then(|id| {
                                    accounts_context
                                        .accounts
                                        .get()
                                        .accounts
                                        .into_iter()
                                        .find(|acc| &acc.account_id == id)
                                })
                            {
                                Some(account) => {
                                    match &account.secret_key {
                                        SecretKeyHolder::Ledger { path, public_key: _ } => {
                                            let ledger_derivation_path_display = path.clone();
                                            view! {
                                                <div class="p-4 rounded-lg bg-amber-950/30 border border-amber-700/30">
                                                    <div class="flex items-center gap-2 mb-2">
                                                        <Icon
                                                            icon=icondata::LuInfo
                                                            width="16"
                                                            height="16"
                                                            attr:class="text-amber-400"
                                                        />
                                                        <span class="text-amber-400 font-medium">
                                                            {move || {
                                                                TranslationKey::PagesSettingsAccountBadgeLedgerAccount
                                                                    .format(&[])
                                                            }}
                                                        </span>
                                                    </div>
                                                    <div class="text-sm text-amber-200 mb-3">
                                                        {move || {
                                                            TranslationKey::PagesSettingsAccountExportLedgerInstructions
                                                                .format(&[])
                                                        }}
                                                    </div>
                                                    <div class="text-sm text-amber-300">
                                                        {move || {
                                                            let path_view = view! {
                                                                <span class="font-mono">
                                                                    {ledger_derivation_path_display.clone()}
                                                                </span>
                                                            }
                                                                .into_any();
                                                            TranslationKey::PagesSettingsAccountExportDerivationPathLine
                                                                .format_view(vec![("path", path_view)])
                                                        }}
                                                    </div>
                                                </div>
                                            }
                                                .into_any()
                                        }
                                        SecretKeyHolder::SecretKey(secret_key) => {
                                            let seed_phrase_exists = account.seed_phrase.is_some();
                                            let is_ed25519 = matches!(
                                                secret_key.key_type(),
                                                KeyType::ED25519
                                            );
                                            let seed_phrase_badge = match (
                                                secret_key.key_type(),
                                                &account.seed_phrase,
                                            ) {
                                                (_, None) => ().into_any(),
                                                (KeyType::MLDSA65, Some(seed_phrase))
                                                    if intear_seed_phrase::proprietary_mldsa65_secret_key_from_phrase(
                                                        seed_phrase,
                                                    )
                                                        .as_ref() == Ok(secret_key) =>
                                                {
                                                    let account = account.clone();
                                                    let seed_phrase = seed_phrase.clone();
                                                    view! {
                                                        <Show
                                                            when=move || !migrating_to_nep649.get()
                                                            fallback=move || {
                                                                view! {
                                                                    <div class="mt-2 inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-xs font-medium bg-neutral-800 text-neutral-300 border border-neutral-700">
                                                                        <div class="animate-spin rounded-full h-3 w-3 border-b-2 border-current"></div>
                                                                        {move || {
                                                                            TranslationKey::PagesSettingsAccountMigrationInProgress
                                                                                .format(&[])
                                                                        }}
                                                                    </div>
                                                                }
                                                            }
                                                        >
                                                            <div class="mt-3 flex items-center justify-between gap-2">
                                                                <div class="inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium bg-amber-500/10 text-amber-300 border border-amber-400/20">
                                                                    {move || {
                                                                        TranslationKey::PagesSettingsAccountExportBadgeIntearWalletOnly
                                                                            .format(&[])
                                                                    }}
                                                                </div>
                                                                <button
                                                                    class="flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-medium bg-amber-400 hover:bg-amber-300 text-black transition-colors cursor-pointer"
                                                                    on:click={
                                                                        let account = account.clone();
                                                                        let seed_phrase = seed_phrase.clone();
                                                                        move |_| migrate_to_nep649(
                                                                            account.clone(),
                                                                            seed_phrase.clone(),
                                                                        )
                                                                    }
                                                                >
                                                                    <Icon icon=icondata::LuRefreshCw width="13" height="13" />
                                                                    {move || {
                                                                        TranslationKey::PagesSettingsAccountButtonMigrate
                                                                            .format(&[])
                                                                    }}
                                                                </button>
                                                            </div>
                                                            <p class="mt-2 text-xs text-neutral-400 leading-relaxed">
                                                                {move || {
                                                                    TranslationKey::PagesSettingsAccountMigrationDescription
                                                                        .format(&[])
                                                                }}
                                                            </p>
                                                            <Show when=move || has_migration_error.get()>
                                                                <p class="mt-2 text-xs text-red-400 leading-relaxed">
                                                                    {move || {
                                                                        TranslationKey::PagesSettingsAccountErrMigration.format(&[])
                                                                    }}
                                                                </p>
                                                            </Show>
                                                        </Show>
                                                    }
                                                        .into_any()
                                                }
                                                (KeyType::ED25519 | KeyType::MLDSA65, Some(_)) => ().into_any(),
                                                (KeyType::SECP256K1, Some(_)) => {
                                                    view! {
                                                        <div class="mt-2 inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium bg-amber-500/10 text-amber-300 border border-amber-400/20">
                                                            {move || {
                                                                TranslationKey::PagesSettingsAccountExportBadgeIntearWalletOnly
                                                                    .format(&[])
                                                            }}
                                                        </div>
                                                    }
                                                        .into_any()
                                                }
                                            };
                                            view! {
                                                <div class="p-4 rounded-lg bg-neutral-900">
                                                    <div class="flex items-center justify-between">
                                                        <div class="text-sm text-neutral-400">
                                                            {move || {
                                                                TranslationKey::PagesSettingsAccountLabelSeedPhrase
                                                                    .format(&[])
                                                            }}
                                                        </div>
                                                        <Show when=move || seed_phrase_exists>
                                                            <button
                                                                on:click=copy_seed
                                                                class="flex items-center gap-2 px-3 py-1 text-sm rounded-t bg-neutral-800 hover:bg-neutral-700 transition-colors"
                                                            >
                                                                <Icon icon=icondata::LuCopy width="16" height="16" />
                                                                <span>
                                                                    {move || {
                                                                        if copied_seed.get() {
                                                                            TranslationKey::PagesSettingsAccountButtonCopied.format(&[])
                                                                        } else {
                                                                            TranslationKey::PagesSettingsAccountButtonCopy.format(&[])
                                                                        }
                                                                    }}
                                                                </span>
                                                            </button>
                                                        </Show>
                                                    </div>
                                                    <div class="font-mono text-sm p-3 rounded bg-neutral-800">
                                                        {match &account.seed_phrase {
                                                            Some(seed) => view! { <div>{seed.clone()}</div> }.into_any(),
                                                            None => {
                                                                view! {
                                                                    <div class="text-neutral-400">
                                                                        {move || {
                                                                            TranslationKey::PagesSettingsAccountSeedPhraseUnknown
                                                                                .format(&[])
                                                                        }}
                                                                    </div>
                                                                }
                                                                    .into_any()
                                                            }
                                                        }}
                                                    </div>
                                                    {seed_phrase_badge}
                                                </div>

                                                <div class="p-4 rounded-lg bg-neutral-900">
                                                    <div class="flex items-center justify-between">
                                                        <div class="text-sm text-neutral-400">
                                                            {move || {
                                                                TranslationKey::PagesSettingsAccountLabelPrivateKey
                                                                    .format(&[])
                                                            }}
                                                        </div>
                                                        <button
                                                            on:click=copy_key
                                                            class="flex items-center gap-2 px-3 py-1 text-sm rounded-t bg-neutral-800 hover:bg-neutral-700 transition-colors"
                                                        >
                                                            <Icon icon=icondata::LuCopy width="16" height="16" />
                                                            <span>
                                                                {move || {
                                                                    if copied_key.get() {
                                                                        TranslationKey::PagesSettingsAccountButtonCopied.format(&[])
                                                                    } else {
                                                                        TranslationKey::PagesSettingsAccountButtonCopy.format(&[])
                                                                    }
                                                                }}
                                                            </span>
                                                        </button>
                                                    </div>
                                                    <div class="font-mono text-sm p-3 rounded bg-neutral-800 break-all">
                                                        {secret_key.to_string()}
                                                    </div>
                                                    <Show when=move || !is_ed25519>
                                                        <div class="mt-2 inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium bg-emerald-500/10 text-emerald-300 border border-emerald-400/20">
                                                            {move || {
                                                                TranslationKey::PagesSettingsAccountExportBadgeAllWallets
                                                                    .format(&[])
                                                            }}
                                                        </div>
                                                    </Show>
                                                </div>
                                            }
                                                .into_any()
                                        }
                                    }
                                }
                                None => {
                                    view! {
                                        <div class="p-4 rounded-lg bg-red-950/30 border border-red-700/30">
                                            <div class="text-red-400">
                                                {move || {
                                                    TranslationKey::PagesSettingsAccountErrorNoAccountSelected
                                                        .format(&[])
                                                }}
                                            </div>
                                        </div>
                                    }
                                        .into_any()
                                }
                            }
                        }}
                    </Show>
                </div>
            </div>

            // Ledger section
            {move || {
                let is_ledger_account = accounts_context
                    .accounts
                    .get()
                    .selected_account_id
                    .as_ref()
                    .and_then(|id| {
                        accounts_context
                            .accounts
                            .get()
                            .accounts
                            .into_iter()
                            .find(|acc| &acc.account_id == id)
                    })
                    .map(|acc| matches!(acc.secret_key, SecretKeyHolder::Ledger { .. }))
                    .unwrap_or(false);
                if is_ledger_account {
                    view! {
                        <div class="space-y-4">
                            <Show when=move || ledger_error.get().is_some()>
                                <div class="p-4 bg-red-950/30 border border-red-700/30 rounded-lg">
                                    <div class="flex items-center gap-2 text-red-400">
                                        <Icon
                                            icon=icondata::LuTriangleAlert
                                            width="20"
                                            height="20"
                                        />
                                        <span class="font-medium">
                                            {move || {
                                                TranslationKey::PagesSettingsAccountLedgerErrorHeading
                                                    .format(&[])
                                            }}
                                        </span>
                                    </div>
                                    <p class="text-red-300 text-sm mt-2">
                                        {move || ledger_error.get().unwrap_or_default()}
                                    </p>
                                </div>
                            </Show>
                            <button
                                on:click=move |_| {
                                    let Some(selected_account_id) = accounts_context
                                        .accounts
                                        .get_untracked()
                                        .selected_account_id else {
                                        return;
                                    };
                                    let Some(current_public_key) = accounts_context
                                        .accounts
                                        .get_untracked()
                                        .accounts
                                        .into_iter()
                                        .find(|acc| acc.account_id == selected_account_id)
                                        .map(|acc| acc.secret_key.public_key()) else {
                                        return;
                                    };
                                    set_ledger_error.set(None);
                                    let (new_mnemonic_string, new_secret_key) =
                                        intear_seed_phrase::generate(KeyType::ED25519).unwrap();
                                    let new_public_key = new_secret_key.public_key();
                                    let rpc_client = rpc_context.client.get_untracked();
                                    spawn_local(async move {
                                        match rpc_client
                                            .view_access_key_list(
                                                selected_account_id.clone(),
                                                QueryFinality::Finality(Finality::Final),
                                            )
                                            .await
                                        {
                                            Ok(keys) => {
                                                let Some(keys) = get_full_public_keys_data(
                                                    keys.keys,
                                                    &current_public_key,
                                                    &network.get_untracked(),
                                                )
                                                .await
                                                else {
                                                    set_ledger_error.set(Some(
                                                        TranslationKey::PagesSettingsAccountErrCannotRemoveMldsa65Key
                                                            .format(&[]),
                                                    ));
                                                    return;
                                                };
                                                let mut actions: Vec<Action> = Vec::new();
                                                for (key_info, public_key) in keys {                                                    if matches!(
                                                        key_info.access_key.permission,
                                                        AccessKeyPermissionView::FullAccess
                                                    ) {
                                                        actions.push(Action::DeleteKey(Box::new(
                                                            DeleteKeyAction { public_key },
                                                        )));
                                                    }
                                                }
                                                actions
                                                    .push(
                                                        Action::AddKey(
                                                            Box::new(AddKeyAction {
                                                                public_key: new_public_key.clone(),
                                                                access_key: AccessKey {
                                                                    nonce: 0,
                                                                    permission: AccessKeyPermission::FullAccess,
                                                                },
                                                            }),
                                                        ),
                                                    );

                                                add_security_log(
                                                    SecurityLogEvent::DisconnectedLedger {
                                                        new_public_key: new_public_key.clone(),
                                                        new_secret_key: new_secret_key.clone(),
                                                    },
                                                    selected_account_id.clone(),
                                                    accounts_context,
                                                );
                                                accounts_context.set_accounts.update(|accounts| {
                                                    accounts
                                                        .accounts
                                                        .iter_mut()
                                                        .find(|acc| acc.account_id == selected_account_id)
                                                        .unwrap()
                                                        .protect_key_rotation();
                                                });
                                                let (receiver, transaction) = EnqueuedTransaction::create(
                                                    TranslationKey::MiscTransactionDisconnectLedger.format(&[]),
                                                    selected_account_id.clone(),
                                                    selected_account_id.clone(),
                                                    actions,
                                                    true,
                                                );
                                                add_transaction.update(|q| q.push(transaction));
                                                match receiver.await {
                                                    Ok(Ok(_details)) => {
                                                        accounts_context
                                                            .set_accounts
                                                            .update(|accts| {
                                                                for acc in accts.accounts.iter_mut() {
                                                                    if acc.account_id == selected_account_id {
                                                                        acc.secret_key = SecretKeyHolder::SecretKey(
                                                                            new_secret_key.clone(),
                                                                        );
                                                                        acc.seed_phrase = Some(new_mnemonic_string.clone());
                                                                    }
                                                                }
                                                            });
                                                    }
                                                    Ok(Err(err)) => {
                                                        log::error!("Failed to disconnect Ledger: {}", err);
                                                    }
                                                    Err(_) => {
                                                        log::error!("Failed to receive transaction result");
                                                    }
                                                }
                                            }
                                            Err(err) => {
                                                log::error!(
                                                    "Failed to fetch access key list for Ledger disconnect: {}",
                                                        err
                                                );
                                            }
                                        }
                                    });
                                }
                                class="flex items-center justify-center gap-2 p-4 rounded-lg bg-orange-500/10 hover:bg-orange-500/20 text-orange-400 transition-colors font-medium cursor-pointer w-full"
                            >
                                <Icon icon=icondata::LuUnlink width="20" height="20" />
                                <span>
                                    {move || {
                                        TranslationKey::PagesSettingsAccountDisconnectLedger.format(&[])
                                    }}
                                </span>
                            </button>
                        </div>
                    }
                        .into_any()
                } else {
                    view! {
                        <div class="space-y-4">
                            <Show when=move || !ledger_connected.get()>
                                <button
                                    on:click=move |_| request_ledger_connection()
                                    class="flex items-center justify-center gap-2 p-4 rounded-lg bg-purple-500/10 hover:bg-purple-500/20 text-purple-400 transition-colors font-medium cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed w-full"
                                    disabled=move || ledger_connection_in_progress.get()
                                >
                                    <Show when=move || ledger_connection_in_progress.get()>
                                        <div class="animate-spin rounded-full h-5 w-5 border-b-2 border-purple-400"></div>
                                        <span>
                                            {move || {
                                                TranslationKey::PagesSettingsAccountConnectingLedger
                                                    .format(&[])
                                            }}
                                        </span>
                                    </Show>
                                    <Show when=move || !ledger_connection_in_progress.get()>
                                        <Icon icon=icondata::LuWallet width="20" height="20" />
                                        <span>
                                            {move || {
                                                TranslationKey::PagesSettingsAccountConnectLedger
                                                    .format(&[])
                                            }}
                                        </span>
                                    </Show>
                                </button>
                            </Show>

                            <Show when=move || ledger_connected.get()>
                                <div class="space-y-4">
                                    <DerivationPathInput
                                        ledger_account_number=ledger_account_number
                                        set_ledger_account_number=set_ledger_account_number
                                        ledger_change_number=ledger_change_number
                                        set_ledger_change_number=set_ledger_change_number
                                        ledger_address_number=ledger_address_number
                                        set_ledger_address_number=set_ledger_address_number
                                        on_change=on_path_change.into()
                                    />

                                    <Show when=move || ledger_error.get().is_some()>
                                        <div class="p-4 bg-red-950/30 border border-red-700/30 rounded-lg">
                                            <div class="flex items-center gap-2 text-red-400">
                                                <Icon
                                                    icon=icondata::LuTriangleAlert
                                                    width="20"
                                                    height="20"
                                                />
                                                <span class="font-medium">
                                                    {move || {
                                                        TranslationKey::PagesSettingsAccountLedgerErrorHeading
                                                            .format(&[])
                                                    }}
                                                </span>
                                            </div>
                                            <p class="text-red-300 text-sm mt-2">
                                                {move || ledger_error.get().unwrap_or_default()}
                                            </p>
                                        </div>
                                    </Show>

                                    <Show when=move || ledger_current_key_data.get().is_none()>
                                        <button
                                            on:click=move |_| {
                                                set_ledger_getting_public_key(true);
                                                set_ledger_current_key_data.set(None);
                                                set_ledger_error.set(None);
                                                let path = ledger_input_hd_path_input.get_untracked();
                                                let ledger_mode = config_context
                                                    .config
                                                    .get_untracked()
                                                    .ledger_mode;
                                                let request = JsWalletRequest::LedgerGetPublicKey {
                                                    path,
                                                    mode: ledger_mode,
                                                };
                                                match serialize_to_js_value(&request) {
                                                    Ok(js_value) => {
                                                        let origin = window()
                                                            .location()
                                                            .origin()
                                                            .unwrap_or_else(|_| "*".to_string());
                                                        if window().post_message(&js_value, &origin).is_err() {
                                                            set_ledger_error
                                                                .set(
                                                                    Some(
                                                                        TranslationKey::PagesSettingsAccountErrLedgerPublicKeyPostMessage
                                                                            .format(&[]),
                                                                    ),
                                                                );
                                                            set_ledger_getting_public_key(false);
                                                        }
                                                    }
                                                    _ => {
                                                        set_ledger_error
                                                            .set(
                                                                Some(
                                                                    TranslationKey::PagesSettingsAccountErrLedgerPublicKeySerialize
                                                                        .format(&[]),
                                                                ),
                                                            );
                                                        set_ledger_getting_public_key(false);
                                                    }
                                                }
                                            }
                                            class="w-full flex items-center justify-center gap-2 p-4 rounded-lg bg-purple-500/10 hover:bg-purple-500/20 text-purple-400 transition-colors font-medium cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
                                            disabled=move || ledger_getting_public_key.get()
                                        >
                                            <Show when=move || ledger_getting_public_key.get()>
                                                <div class="animate-spin rounded-full h-5 w-5 border-b-2 border-purple-400"></div>
                                                <span>
                                                    {move || {
                                                        TranslationKey::PagesSettingsAccountConfirmInLedger
                                                            .format(&[])
                                                    }}
                                                </span>
                                            </Show>
                                            <Show when=move || !ledger_getting_public_key.get()>
                                                <Icon icon=icondata::LuKey width="20" height="20" />
                                                <span>
                                                    {move || {
                                                        TranslationKey::PagesSettingsAccountGetPublicKey.format(&[])
                                                    }}
                                                </span>
                                            </Show>
                                        </button>
                                    </Show>

                                    <Show when=move || ledger_current_key_data.get().is_some()>
                                        <button
                                            on:click=move |_| {
                                                let Some((path, public_key)) = ledger_current_key_data.get()
                                                else {
                                                    return;
                                                };
                                                set_ledger_error.set(None);
                                                let rpc_client = rpc_context.client.get_untracked();
                                                let selected_account_id_opt = accounts_context
                                                    .accounts
                                                    .get_untracked()
                                                    .selected_account_id
                                                    .clone();
                                                let current_public_key = selected_account_id_opt
                                                    .as_ref()
                                                    .and_then(|selected_account_id| {
                                                        accounts_context
                                                            .accounts
                                                            .get_untracked()
                                                            .accounts
                                                            .into_iter()
                                                            .find(|acc| {
                                                                &acc.account_id == selected_account_id
                                                            })
                                                            .map(|acc| acc.secret_key.public_key())
                                                    });
                                                spawn_local(async move {
                                                    let Some(selected_account_id) = selected_account_id_opt
                                                    else {
                                                        return;
                                                    };
                                                    let Some(current_public_key) = current_public_key
                                                    else {
                                                        return;
                                                    };
                                                    match rpc_client
                                                        .view_access_key_list(
                                                            selected_account_id.clone(),
                                                            QueryFinality::Finality(Finality::Final),
                                                        )
                                                        .await
                                                    {
                                                        Ok(keys) => {
                                                            let Some(keys) = get_full_public_keys_data(
                                                                keys.keys,
                                                                &current_public_key,
                                                                &network.get_untracked(),
                                                            )
                                                            .await
                                                            else {                                                                set_ledger_error.set(Some(
                                                                    TranslationKey::PagesSettingsAccountErrCannotRemoveMldsa65Key
                                                                        .format(&[]),
                                                                ));
                                                                return;
                                                            };
                                                            let mut actions: Vec<Action> = Vec::new();
                                                            for (key_info, public_key) in keys {                                                                if matches!(
                                                                    key_info.access_key.permission,
                                                                    AccessKeyPermissionView::FullAccess
                                                                ) {
                                                                    actions.push(Action::DeleteKey(
                                                                        Box::new(DeleteKeyAction {
                                                                            public_key,
                                                                        }),
                                                                    ));
                                                                }
                                                            }
                                                            actions
                                                                .push(
                                                                    Action::AddKey(
                                                                        Box::new(AddKeyAction {
                                                                            public_key: public_key.clone(),
                                                                            access_key: AccessKey {
                                                                                nonce: 0,
                                                                                permission: AccessKeyPermission::FullAccess,
                                                                            },
                                                                        }),
                                                                    ),
                                                                );

                                                            accounts_context.set_accounts.update(|accounts| {
                                                                accounts
                                                                    .accounts
                                                                    .iter_mut()
                                                                    .find(|acc| acc.account_id == selected_account_id)
                                                                    .unwrap()
                                                                    .protect_key_rotation();
                                                            });
                                                            let (receiver, transaction) = EnqueuedTransaction::create(
                                                                TranslationKey::MiscTransactionConnectLedger.format(&[]),
                                                                selected_account_id.clone(),
                                                                selected_account_id.clone(),
                                                                actions,
                                                                true,
                                                            );
                                                            add_transaction.update(|q| q.push(transaction));
                                                            match receiver.await {
                                                                Ok(Ok(_details)) => {
                                                                    accounts_context
                                                                        .set_accounts
                                                                        .update(|accts| {
                                                                            for acc in accts.accounts.iter_mut() {
                                                                                if acc.account_id == selected_account_id {
                                                                                    acc.secret_key = SecretKeyHolder::Ledger {
                                                                                        path: path.clone(),
                                                                                        public_key: public_key.clone(),
                                                                                    };
                                                                                    acc.seed_phrase = None;
                                                                                }
                                                                            }
                                                                        });
                                                                    add_security_log(
                                                                        SecurityLogEvent::ConnectedLedger {
                                                                            path: path.clone(),
                                                                            public_key: public_key.clone(),
                                                                        },
                                                                        selected_account_id.clone(),
                                                                        accounts_context,
                                                                    );
                                                                }
                                                                Ok(Err(err)) => {
                                                                    log::error!(
                                                                        "Failed to connect Ledger: {}",
                                                                        err
                                                                    );
                                                                }
                                                                Err(_) => {
                                                                    log::error!("Failed to receive transaction result");
                                                                }
                                                            }
                                                        }
                                                        Err(err) => {
                                                            log::error!(
                                                                "Failed to fetch access key list for Ledger connect: {}",
                                                                err
                                                            );
                                                        }
                                                    }
                                                });
                                            }
                                            class="w-full flex items-center justify-center gap-2 p-4 rounded-lg bg-green-500/10 hover:bg-green-500/20 text-green-400 transition-colors font-medium cursor-pointer"
                                        >
                                            <Icon icon=icondata::LuCheck width="20" height="20" />
                                            <span>
                                                {move || {
                                                    TranslationKey::PagesSettingsAccountCompleteLedgerConnection
                                                        .format(&[])
                                                }}
                                            </span>
                                        </button>
                                    </Show>
                                </div>
                            </Show>
                        </div>
                    }
                        .into_any()
                }
            }}

            // Smart Wallet Version section
            <Show when=move || {
                let is_ledger = accounts_context
                    .accounts
                    .get()
                    .selected_account_id
                    .as_ref()
                    .and_then(|id| {
                        accounts_context
                            .accounts
                            .get()
                            .accounts
                            .into_iter()
                            .find(|acc| &acc.account_id == id)
                    })
                    .map(|acc| matches!(acc.secret_key, SecretKeyHolder::Ledger { .. }))
                    .unwrap_or(false);
                network.get() == Network::Testnet && !is_ledger
            }>
                <Suspense fallback=move || {
                    view! {
                        <div class="text-sm text-neutral-400">
                            {move || {
                                TranslationKey::PagesSettingsAccountSmartWalletLoading.format(&[])
                            }}
                        </div>
                    }
                }>
                    {move || {
                        smart_wallet_version
                            .get()
                            .map(|result| {
                                match result {
                                    Ok(None) => {
                                        view! {
                                            <div class="flex flex-col gap-4">
                                                <div class="flex flex-col gap-2">
                                                    <button
                                                        on:click=move |_| {
                                                            if let Some(selected_account_id) = accounts_context
                                                                .accounts
                                                                .get()
                                                                .selected_account_id
                                                            {
                                                                let action = Action::UseGlobalContract(
                                                                    Box::new(UseGlobalContractAction {
                                                                        contract_identifier: GlobalContractIdentifier::CodeHash(
                                                                            CURRENT_SMART_WALLET_VERSION,
                                                                        ),
                                                                    }),
                                                                );
                                                                let (receiver, transaction) = EnqueuedTransaction::create(
                                                                    TranslationKey::MiscTransactionDeploySmartWallet
                                                                        .format(&[]),
                                                                    selected_account_id.clone(),
                                                                    selected_account_id,
                                                                    vec![action],
                                                                    true,
                                                                );
                                                                add_transaction.update(|queue| queue.push(transaction));
                                                                spawn_local(async move {
                                                                    match receiver.await {
                                                                        Ok(Ok(_details)) => {
                                                                            smart_wallet_version.refetch();
                                                                        }
                                                                        Ok(Err(err)) => {
                                                                            log::error!("Smart wallet transaction failed: {}", err);
                                                                        }
                                                                        Err(_) => {
                                                                            log::error!("Failed to receive transaction result");
                                                                        }
                                                                    }
                                                                });
                                                            }
                                                        }
                                                        class="relative flex items-center justify-center p-4 rounded-lg bg-linear-to-r from-purple-600 via-blue-600 to-cyan-500 hover:from-purple-700 hover:via-blue-700 hover:to-cyan-600 transition-all duration-300 cursor-pointer shadow-lg hover:shadow-xl transform hover:scale-[1.02] overflow-hidden group"
                                                    >
                                                        <div class="absolute inset-0 bg-linear-to-r from-transparent via-white/20 to-transparent transform skew-x-12 -translate-x-full group-hover:translate-x-full transition-transform duration-1000"></div>
                                                        <span class="relative z-10 font-semibold text-white flex items-center gap-2">
                                                            <Icon icon=icondata::LuSparkles width="20" height="20" />
                                                            {move || {
                                                                TranslationKey::PagesSettingsAccountSmartWalletEnableButton
                                                                    .format(&[])
                                                            }}
                                                            <Icon icon=icondata::LuSparkles width="20" height="20" />
                                                        </span>
                                                    </button>
                                                    <div class="text-xs text-amber-400 bg-amber-950/30 border border-amber-700/30 rounded-lg p-3 flex items-center gap-2">
                                                        <Icon
                                                            icon=icondata::LuTriangleAlert
                                                            width="16"
                                                            height="16"
                                                        />
                                                        <span>
                                                            {move || {
                                                                TranslationKey::PagesSettingsAccountSmartWalletExperimentalWarning
                                                                    .format(&[])
                                                            }}
                                                        </span>
                                                    </div>
                                                </div>
                                            </div>
                                        }
                                            .into_any()
                                    }
                                    Ok(Some(current_version)) => {
                                        let is_latest = current_version.0
                                            == CURRENT_SMART_WALLET_VERSION;
                                        let latest_version_info = &SMART_WALLET_VERSIONS[0];
                                        let cumulative_changes: Vec<TranslationKey> = if let Some(
                                            current_index,
                                        ) = SMART_WALLET_VERSIONS
                                            .iter()
                                            .position(|(hash, _, _)| *hash == current_version.0)
                                        {
                                            SMART_WALLET_VERSIONS[0..current_index]
                                                .iter()
                                                .flat_map(|(_, _, changes)| changes.iter().copied())
                                                .collect()
                                        } else {
                                            log::error!("Failed to find current version index");
                                            vec![]
                                        };

                                        view! {
                                            <div class="flex flex-col gap-4">
                                                <div class="flex flex-col gap-2">
                                                    <div class="text-lg font-medium">
                                                        {move || {
                                                            TranslationKey::PagesSettingsAccountSmartWalletHeading
                                                                .format(&[])
                                                        }}
                                                    </div>
                                                    <Show when=move || !is_latest>
                                                        <div class="p-4 rounded-lg bg-blue-950/30 border border-blue-700/30">
                                                            <div class="text-sm font-medium text-blue-300 mb-2">
                                                                {move || {
                                                                    let date = latest_version_info
                                                                        .1
                                                                        .format("%B %d, %Y")
                                                                        .to_string();
                                                                    TranslationKey::PagesSettingsAccountSmartWalletNewVersionHeading
                                                                        .format(&[("date", &date)])
                                                                }}
                                                            </div>
                                                            <div class="text-sm text-blue-200 mb-3">
                                                                {move || {
                                                                    TranslationKey::PagesSettingsAccountSmartWalletWhatsNew
                                                                        .format(&[])
                                                                }}
                                                            </div>
                                                            <ul class="text-sm text-blue-100 space-y-1 mb-4">
                                                                {cumulative_changes
                                                                    .iter()
                                                                    .map(|change_key| {
                                                                        let change_key = *change_key;
                                                                        view! {
                                                                            <li class="flex items-start gap-2">
                                                                                <span class="text-blue-400">-</span>
                                                                                <span>{change_key.format(&[])}</span>
                                                                            </li>
                                                                        }
                                                                    })
                                                                    .collect_view()}
                                                            </ul>
                                                            <button
                                                                on:click=move |_| {
                                                                    if let Some(selected_account_id) = accounts_context
                                                                        .accounts
                                                                        .get()
                                                                        .selected_account_id
                                                                    {
                                                                        let before_upgrade = Action::FunctionCall(
                                                                            Box::new(FunctionCallAction {
                                                                                method_name: "before_upgrade".to_string(),
                                                                                args: serde_json::to_vec(&serde_json::json!({})).unwrap(),
                                                                                gas: NearGas::from_tgas(5).into(),
                                                                                deposit: NearToken::from_yoctonear(0),
                                                                            }),
                                                                        );
                                                                        let use_global_contract = Action::UseGlobalContract(
                                                                            Box::new(UseGlobalContractAction {
                                                                                contract_identifier: GlobalContractIdentifier::CodeHash(
                                                                                    CURRENT_SMART_WALLET_VERSION,
                                                                                ),
                                                                            }),
                                                                        );
                                                                        let after_upgrade = Action::FunctionCall(
                                                                            Box::new(FunctionCallAction {
                                                                                method_name: "after_upgrade".to_string(),
                                                                                args: serde_json::to_vec(&serde_json::json!({})).unwrap(),
                                                                                gas: NearGas::from_tgas(30).into(),
                                                                                deposit: NearToken::from_yoctonear(0),
                                                                            }),
                                                                        );
                                                                        let (receiver, transaction) = EnqueuedTransaction::create(
                                                                            TranslationKey::MiscTransactionUpdateSmartWallet
                                                                                .format(&[]),
                                                                            selected_account_id.clone(),
                                                                            selected_account_id,
                                                                            if supports_feature(
                                                                                current_version.0,
                                                                                MIGRATIONS_ADDED_VERSION,
                                                                            ) {
                                                                                vec![before_upgrade, use_global_contract, after_upgrade]
                                                                            } else {
                                                                                vec![use_global_contract, after_upgrade]
                                                                            },
                                                                            true,
                                                                        );
                                                                        add_transaction.update(|queue| queue.push(transaction));
                                                                        spawn_local(async move {
                                                                            match receiver.await {
                                                                                Ok(Ok(_details)) => {
                                                                                    smart_wallet_version.refetch();
                                                                                }
                                                                                Ok(Err(err)) => {
                                                                                    log::error!("Smart wallet update failed: {}", err);
                                                                                }
                                                                                Err(_) => {
                                                                                    log::error!("Failed to receive update result");
                                                                                }
                                                                            }
                                                                        });
                                                                    }
                                                                }
                                                                class="w-full flex items-center justify-center gap-2 p-3 rounded-lg bg-blue-600 hover:bg-blue-700 transition-colors font-medium text-white cursor-pointer"
                                                            >
                                                                <Icon icon=icondata::LuDownload width="16" height="16" />
                                                                {move || {
                                                                    TranslationKey::PagesSettingsAccountSmartWalletUpdateButton
                                                                        .format(&[])
                                                                }}
                                                            </button>
                                                        </div>
                                                    </Show>
                                                </div>
                                            </div>
                                        }
                                            .into_any()
                                    }
                                    Err(err) => {
                                        view! { <div class="text-sm text-red-400">{err}</div> }
                                            .into_any()
                                    }
                                }
                            })
                            .unwrap_or_else(|| ().into_any())
                    }}
                </Suspense>
            </Show>

            <Show when=move || {
                accounts_context
                    .accounts
                    .get()
                    .selected_account_id
                    .as_ref()
                    .and_then(|id| {
                        accounts_context
                            .accounts
                            .get()
                            .accounts
                            .into_iter()
                            .find(|acc| &acc.account_id == id)
                    })
                    .map(|acc| matches!(acc.secret_key, SecretKeyHolder::Ledger { .. }))
                    .unwrap_or(false)
            }>
                <div class="text-sm text-neutral-400 p-4 bg-neutral-900 rounded-lg">
                    {move || {
                        TranslationKey::PagesSettingsAccountSmartWalletNotAvailableLedger
                            .format(&[])
                    }}
                </div>
            </Show>

            // Bettear Bot section
            <Show when=move || {
                network.get() == Network::Mainnet
                    && accounts_context
                        .accounts
                        .get()
                        .selected_account_id
                        .as_ref()
                        .map(|id| id.as_str().ends_with(BETTEAR_BOT_ACCOUNT_SUFFIX))
                        .unwrap_or(false)
            }>
                <Suspense fallback=move || {
                    view! {
                        <div class="flex flex-col gap-4">
                            <div class="flex flex-col gap-2">
                                <div class="flex items-center justify-between">
                                    <div class="text-lg font-medium">
                                        {move || {
                                            TranslationKey::PagesSettingsAccountBettearTitle.format(&[])
                                        }}
                                    </div>
                                    <img
                                        src="/bettearbot-small.webp"
                                        alt=move || {
                                            TranslationKey::PagesSettingsAccountBettearImageAlt
                                                .format(&[])
                                        }
                                        class="w-16 h-16 shrink-0"
                                    />
                                </div>
                                <div class="text-sm text-neutral-400">
                                    {move || {
                                        TranslationKey::PagesSettingsAccountBettearDescription
                                            .format(&[])
                                    }}
                                </div>
                            </div>

                            <button
                                class="flex items-center justify-center gap-2 p-4 rounded-lg transition-colors font-medium opacity-50 cursor-not-allowed bg-neutral-800"
                                disabled=move || bettear_bot_change_in_progress.get()
                            >
                                <div class="animate-spin rounded-full h-5 w-5 border-b-2 border-current"></div>
                                <span>
                                    {move || {
                                        TranslationKey::PagesSettingsAccountBettearLoading
                                            .format(&[])
                                    }}
                                </span>
                            </button>
                        </div>
                    }
                }>
                    {move || {
                        bettear_bot_key_status
                            .get()
                            .map(|has_key| {
                                view! {
                                    <div class="flex flex-col gap-4">
                                        <div class="flex flex-col gap-2">
                                            <div class="flex items-center justify-between">
                                                <div class="text-lg font-medium">
                                                    {move || {
                                                        TranslationKey::PagesSettingsAccountBettearTitle.format(&[])
                                                    }}
                                                </div>
                                                <img
                                                    src="/bettearbot-small.webp"
                                                    alt=move || {
                                                        TranslationKey::PagesSettingsAccountBettearImageAlt
                                                            .format(&[])
                                                    }
                                                    class="w-16 h-16 shrink-0"
                                                />
                                            </div>
                                            <div class="text-sm text-neutral-400">
                                                {move || {
                                                    TranslationKey::PagesSettingsAccountBettearDescription
                                                        .format(&[])
                                                }}
                                            </div>
                                        </div>

                                        <button
                                            on:click=move |_| {
                                                if bettear_bot_change_in_progress.get_untracked() {
                                                    return;
                                                }
                                                let Some(selected_account_id) = accounts_context
                                                    .accounts
                                                    .get_untracked()
                                                    .selected_account_id else {
                                                    return;
                                                };
                                                set_bettear_bot_change_in_progress(true);
                                                spawn_local(async move {
                                                    let actions = if has_key {
                                                        vec![
                                                            Action::DeleteKey(
                                                                Box::new(DeleteKeyAction {
                                                                    public_key: BETTEAR_BOT_PUBLIC_KEY.parse().unwrap(),
                                                                }),
                                                            ),
                                                        ]
                                                    } else {
                                                        vec![
                                                            Action::AddKey(
                                                                Box::new(AddKeyAction {
                                                                    public_key: BETTEAR_BOT_PUBLIC_KEY.parse().unwrap(),
                                                                    access_key: AccessKey {
                                                                        nonce: 0,
                                                                        permission: AccessKeyPermission::FullAccess,
                                                                    },
                                                                }),
                                                            ),
                                                        ]
                                                    };
                                                    let (receiver, transaction) = EnqueuedTransaction::create(
                                                        if has_key {
                                                            TranslationKey::MiscTransactionUnlinkBettearBot.format(&[])
                                                        } else {
                                                            TranslationKey::MiscTransactionLinkBettearBot.format(&[])
                                                        },
                                                        selected_account_id.clone(),
                                                        selected_account_id.clone(),
                                                        actions,
                                                        true,
                                                    );
                                                    add_transaction.update(|queue| queue.push(transaction));
                                                    match receiver.await {
                                                        Ok(Ok(_details)) => {
                                                            add_security_log(
                                                                if has_key {
                                                                    SecurityLogEvent::UnlinkedBettearBot
                                                                } else {
                                                                    SecurityLogEvent::LinkedBettearBot
                                                                },
                                                                selected_account_id.clone(),
                                                                accounts_context,
                                                            );
                                                            log::info!(
                                                                "Successfully {} Bettear Bot", if has_key { "unlinked" } else { "linked" }
                                                            );
                                                            bettear_bot_key_status.refetch();
                                                            set_bettear_bot_change_in_progress(false);
                                                        }
                                                        Ok(Err(err)) => {
                                                            log::error!(
                                                                "Failed to {} Bettear Bot: {}", if has_key { "unlink" } else { "link" }, err
                                                            );
                                                            set_bettear_bot_change_in_progress(false);
                                                        }
                                                        Err(_) => {
                                                            log::error!("Failed to receive transaction result");
                                                            set_bettear_bot_change_in_progress(false);
                                                        }
                                                    }
                                                });
                                            }
                                            class=move || {
                                                let in_progress = bettear_bot_change_in_progress.get();
                                                format!(
                                                    "flex items-center justify-center gap-2 p-4 rounded-lg transition-colors font-medium cursor-pointer {}",
                                                    if in_progress {
                                                        "opacity-50 cursor-not-allowed bg-neutral-800"
                                                    } else if has_key {
                                                        "bg-red-500/10 hover:bg-red-500/20 text-red-400"
                                                    } else {
                                                        "bg-green-500/10 hover:bg-green-500/20 text-green-400"
                                                    },
                                                )
                                            }
                                            disabled=move || bettear_bot_change_in_progress.get()
                                        >
                                            <Show when=move || bettear_bot_change_in_progress.get()>
                                                <div class="animate-spin rounded-full h-5 w-5 border-b-2 border-current"></div>
                                                <span>
                                                    {move || {
                                                        TranslationKey::PagesSettingsAccountBettearProcessing
                                                            .format(&[])
                                                    }}
                                                </span>
                                            </Show>
                                            <Show when=move || !bettear_bot_change_in_progress.get()>
                                                <Show when=move || has_key>
                                                    <Icon icon=icondata::LuUnlink width="20" height="20" />
                                                    <span>
                                                        {move || {
                                                            TranslationKey::PagesSettingsAccountBettearUnlink
                                                                .format(&[])
                                                        }}
                                                    </span>
                                                </Show>
                                                <Show when=move || !has_key>
                                                    <Icon icon=icondata::LuLink width="20" height="20" />
                                                    <span>
                                                        {move || {
                                                            TranslationKey::PagesSettingsAccountBettearLink.format(&[])
                                                        }}
                                                    </span>
                                                </Show>
                                            </Show>
                                        </button>
                                    </div>
                                }
                                    .into_any()
                            })
                    }}
                </Suspense>
            </Show>
        </div>

        // Create Subaccount section
        <div class="flex flex-col gap-4 p-4">
            <button
                on:click=move |_| {
                    let current_account_id = accounts_context
                        .accounts
                        .get()
                        .selected_account_id
                        .unwrap();
                    let current_account = accounts_context
                        .accounts
                        .get()
                        .accounts
                        .into_iter()
                        .find(|acc| acc.account_id == current_account_id)
                        .unwrap();
                    account_selector_context
                        .set_modal_state
                        .set(ModalState::Creating {
                            parent: AccountCreateParent::SubAccount(
                                current_account.network,
                                current_account.account_id,
                            ),
                            recovery_method: AccountCreateRecoveryMethod::RecoveryPhrase,
                        });
                    log::info!("Creating subaccount");
                    account_selector_context.set_expanded.set(true);
                }
                class="flex items-center justify-center gap-2 p-4 rounded-lg bg-blue-500/10 hover:bg-blue-500/20 text-blue-400 transition-colors font-medium cursor-pointer"
            >
                <Icon icon=icondata::LuPlus width="20" height="20" />
                <span>
                    {move || TranslationKey::PagesSettingsAccountCreateSubaccount.format(&[])}
                </span>
            </button>
        </div>

        <div class="flex flex-col gap-4 p-4">
            <div class="text-lg font-medium">
                {move || {
                    if is_ledger_account() {
                        TranslationKey::PagesSettingsAccountAccessKeySectionTitleLedger.format(&[])
                    } else {
                        TranslationKey::PagesSettingsAccountAccessKeySectionTitleStandard
                            .format(&[])
                    }
                }}
            </div>
            <div class="text-sm text-neutral-400">
                {move || {
                    if is_ledger_account() {
                        TranslationKey::PagesSettingsAccountAccessKeyDescriptionLedger.format(&[])
                    } else {
                        TranslationKey::PagesSettingsAccountAccessKeyDescriptionStandard.format(&[])
                    }
                }}
            </div>

            <Show when=move || is_ledger_account() && ledger_is_only_key.get()>
                <div class="flex items-center gap-2 p-3 rounded-lg bg-green-500/10 border border-green-500/20 text-green-400">
                    <Icon icon=icondata::LuCircleCheck width="16" height="16" />
                    <span class="text-sm">
                        {move || TranslationKey::PagesSettingsAccountLedgerOnlyKeyOk.format(&[])}
                    </span>
                </div>
            </Show>
            <button
                class=move || {
                    let is_disabled = terminating_sessions.get() || checking_keys.get()
                        || (is_ledger_account() && ledger_is_only_key.get());
                    if is_disabled {
                        "flex items-center justify-center gap-2 p-4 rounded-lg bg-neutral-500/10 text-neutral-500 transition-colors opacity-50 cursor-not-allowed"
                    } else {
                        "flex items-center justify-center gap-2 p-4 rounded-lg bg-red-500/10 hover:bg-red-500/20 text-red-500 transition-colors cursor-pointer"
                    }
                }
                disabled=move || {
                    terminating_sessions.get() || checking_keys.get()
                        || (is_ledger_account() && ledger_is_only_key.get())
                }
                on:click=move |_| {
                    set_is_confirmed(false);
                    set_has_terminate_error(false);
                    generate_new_mnemonic(KeyType::ED25519);
                    modal
                        .set(
                            Some(
                                Box::new(move || {
                                    view! {
                                        <TerminateSessionsModal
                                            is_ledger_account=is_ledger_account
                                            terminate_sessions=terminate_sessions
                                            new_mnemonic=new_mnemonic
                                            set_new_mnemonic=set_new_mnemonic
                                            copied_to_clipboard=copied_to_clipboard
                                            set_copied_to_clipboard=set_copied_to_clipboard
                                            is_confirmed=is_confirmed
                                            set_is_confirmed=set_is_confirmed
                                            terminating_sessions=terminating_sessions
                                            has_terminate_error=has_terminate_error
                                            generate_new_mnemonic=generate_new_mnemonic
                                        />
                                    }
                                        .into_any()
                                }),
                            ),
                        );
                }
            >
                <Show when=move || !terminating_sessions.get()>
                    <Icon icon=icondata::LuLogOut width="20" height="20" />
                    <span>
                        {move || {
                            if is_ledger_account() {
                                TranslationKey::PagesSettingsAccountButtonRemoveOtherKeys
                                    .format(&[])
                            } else {
                                TranslationKey::PagesSettingsAccountButtonTerminateSessions
                                    .format(&[])
                            }
                        }}
                    </span>
                </Show>
                <Show when=move || terminating_sessions.get()>
                    <div class="animate-spin rounded-full h-5 w-5 border-b-2 border-red-500"></div>
                    <span>
                        {move || TranslationKey::PagesSettingsAccountButtonTerminating.format(&[])}
                    </span>
                </Show>
                <Show when=move || checking_keys.get()>
                    <div class="animate-spin rounded-full h-5 w-5 border-b-2 border-neutral-500"></div>
                    <span>
                        {move || TranslationKey::PagesSettingsAccountButtonCheckingKeys.format(&[])}
                    </span>
                </Show>
            </button>
            <Show when=move || has_terminate_error.get()>
                <div class="p-4 bg-red-950/30 border border-red-700/30 rounded-lg">
                    <div class="flex items-center gap-2 text-red-400">
                        <Icon icon=icondata::LuTriangleAlert width="20" height="20" />
                        <span class="font-medium">
                            {move || {
                                TranslationKey::PagesSettingsAccountLedgerErrorHeading.format(&[])
                            }}
                        </span>
                    </div>
                    <p class="text-red-300 text-sm mt-2">
                        {move || {
                            TranslationKey::PagesSettingsAccountErrCannotRemoveMldsa65Key
                                .format(&[])
                        }}
                    </p>
                </div>
            </Show>

            <button
                class="flex items-center justify-center gap-2 p-4 rounded-lg bg-red-500/10 hover:bg-red-500/20 text-red-500 transition-colors cursor-pointer"
                on:click=move |_| {
                    let Some(account_id) = accounts_context
                        .accounts
                        .get_untracked()
                        .selected_account_id
                    else {
                        return;
                    };
                    modal.set(Some(Box::new(move || {
                        view! {
                            <LogoutModal
                                account_id=account_id.clone()
                                accounts_context=accounts_context
                            />
                        }
                        .into_any()
                    })));
                }
            >
                <Icon icon=icondata::LuLogOut width="20" height="20" />
                <span>{move || TranslationKey::PagesSettingsAccountLogoutButton.format(&[])}</span>
            </button>
        </div>
    }
}
