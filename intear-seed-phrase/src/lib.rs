mod slip10;

use bip39::Mnemonic;
use near_crypto::{ED25519SecretKey, KeyType, SecretKey};

use crate::slip10::{HARDENED, derive_ed25519, derive_ml_dsa_65, derive_secp256k1, hmac_sha512};

#[allow(clippy::identity_op)]
const DEFAULT_HD_PATH: &[u32] = &[44 | HARDENED, 397 | HARDENED, 0 | HARDENED];

#[allow(clippy::identity_op)]
const DEFAULT_FULL_HD_PATH: &[u32] = &[
    44 | HARDENED,
    397 | HARDENED,
    0 | HARDENED,
    0 | HARDENED,
    1 | HARDENED,
];

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SeedToKeyError {
    #[error("invalid mnemonic")]
    InvalidMnemonic,
    #[error("key derivation failed")]
    DerivationFailed,
}

pub fn english_wordlist() -> &'static [&'static str] {
    bip39::Language::English.word_list()
}

pub fn generated_word_count(key_type: KeyType) -> usize {
    match key_type {
        KeyType::ED25519 | KeyType::SECP256K1 => 12,
        KeyType::MLDSA65 => 18,
    }
}

pub fn generate(key_type: KeyType) -> Result<(String, SecretKey), SeedToKeyError> {
    let mnemonic = Mnemonic::generate(generated_word_count(key_type)).unwrap();
    let secret_key = secret_key_from_seed(&mnemonic.to_seed(""), key_type, DEFAULT_HD_PATH)?;
    Ok((mnemonic.to_string(), secret_key))
}

pub fn secret_key_from_phrase(
    phrase: &str,
    key_type: KeyType,
) -> Result<SecretKey, SeedToKeyError> {
    secret_key_from_seed(&seed_from_phrase(phrase)?, key_type, DEFAULT_HD_PATH)
}

/// All keys that an account imported with this phrase could be using, including
/// ones that are no longer generated.
pub fn recovery_secret_keys_from_phrase(phrase: &str) -> Result<Vec<SecretKey>, SeedToKeyError> {
    let seed = seed_from_phrase(phrase)?;
    Ok(vec![
        secret_key_from_seed(&seed, KeyType::ED25519, DEFAULT_HD_PATH)?,
        secret_key_from_seed(&seed, KeyType::ED25519, DEFAULT_FULL_HD_PATH)?,
        secret_key_from_seed(&seed, KeyType::SECP256K1, DEFAULT_HD_PATH)?,
        secret_key_from_seed(&seed, KeyType::MLDSA65, DEFAULT_HD_PATH)?,
        secret_key_from_seed(&seed, KeyType::MLDSA65, DEFAULT_FULL_HD_PATH)?,
        proprietary_mldsa65_secret_key_from_phrase(phrase)?,
    ])
}

fn seed_from_phrase(phrase: &str) -> Result<[u8; 64], SeedToKeyError> {
    let mnemonic =
        Mnemonic::parse(phrase.to_lowercase()).map_err(|_| SeedToKeyError::InvalidMnemonic)?;
    Ok(mnemonic.to_seed(""))
}

fn secret_key_from_seed(
    seed: &[u8],
    key_type: KeyType,
    path: &[u32],
) -> Result<SecretKey, SeedToKeyError> {
    match key_type {
        KeyType::ED25519 => {
            let key = derive_ed25519(seed, path).ok_or(SeedToKeyError::DerivationFailed)?;
            let signing_key = ed25519_dalek::SigningKey::from_bytes(&key);
            Ok(SecretKey::ED25519(ED25519SecretKey(
                signing_key.to_keypair_bytes(),
            )))
        }
        KeyType::SECP256K1 => {
            let key = derive_secp256k1(seed, path).ok_or(SeedToKeyError::DerivationFailed)?;
            format!("secp256k1:{}", bs58::encode(key).into_string())
                .parse()
                .map_err(|_| SeedToKeyError::DerivationFailed)
        }
        KeyType::MLDSA65 => {
            let key = derive_ml_dsa_65(seed, path).ok_or(SeedToKeyError::DerivationFailed)?;
            near_crypto::ml_dsa_65_from_seed(&key).map_err(|_| SeedToKeyError::DerivationFailed)
        }
    }
}

/// Derivation that Intear Wallet used before NEP-649. New keys must not use it.
pub fn proprietary_mldsa65_secret_key_from_phrase(
    phrase: &str,
) -> Result<SecretKey, SeedToKeyError> {
    let hmac = hmac_sha512(b"Intear seed", &seed_from_phrase(phrase)?);
    let mut mldsa_seed = [0u8; 32];
    mldsa_seed.copy_from_slice(&hmac[..32]);
    near_crypto::ml_dsa_65_from_seed(&mldsa_seed).map_err(|_| SeedToKeyError::DerivationFailed)
}

#[cfg(test)]
mod tests {
    use near_crypto::PublicKeyHandle;

    use super::*;

    const TEST_PHRASE: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    const NEP649_PHRASE: &str = "orbit pill once attitude garbage prefer afford what banner weird path present dream tide unfold despair inject physical lens battle fancy finish fever toward";

    fn recoverable_handles(phrase: &str) -> Vec<String> {
        recovery_secret_keys_from_phrase(phrase)
            .unwrap()
            .into_iter()
            .map(|secret_key| PublicKeyHandle::from(secret_key.public_key()).to_string())
            .collect()
    }

    #[test]
    fn generated_phrases_round_trip() {
        for (key_type, word_count) in [
            (KeyType::ED25519, 12),
            (KeyType::SECP256K1, 12),
            (KeyType::MLDSA65, 18),
        ] {
            let (phrase, generated) = generate(key_type).unwrap();
            assert_eq!(phrase.split_whitespace().count(), word_count);
            assert_eq!(
                secret_key_from_phrase(&phrase, key_type).unwrap(),
                generated
            );
            assert!(
                recovery_secret_keys_from_phrase(&phrase)
                    .unwrap()
                    .contains(&generated)
            );
        }
    }

    #[test]
    fn rejects_invalid_mnemonic() {
        assert_eq!(
            secret_key_from_phrase("not a mnemonic", KeyType::ED25519),
            Err(SeedToKeyError::InvalidMnemonic)
        );
        assert_eq!(
            recovery_secret_keys_from_phrase("not a mnemonic"),
            Err(SeedToKeyError::InvalidMnemonic)
        );
    }

    #[test]
    fn mldsa65_matches_nep649_vectors() {
        let default_path_handle = "ml-dsa-65-hash:9vwLPu52AWDLcuTv6NJrTudA6yAfUYQjScU5123i2pkr";
        let default_full_path_handle =
            "ml-dsa-65-hash:B7BursQU7LJ9SY33VFsfm3rKxnKoutoCnWmSyFqLshqQ";

        let secret_key = secret_key_from_phrase(NEP649_PHRASE, KeyType::MLDSA65).unwrap();
        assert_eq!(
            PublicKeyHandle::from(secret_key.public_key()).to_string(),
            default_path_handle
        );

        let recoverable = recoverable_handles(NEP649_PHRASE);
        assert!(recoverable.contains(&default_path_handle.to_string()));
        assert!(recoverable.contains(&default_full_path_handle.to_string()));
    }

    #[test]
    fn mldsa65_secret_key_parses_from_seed_and_expanded_key() {
        let from_seed: SecretKey = "ml-dsa-65:GdMxikMuRimoKStcDp78N8GXVK54z2HxgNhwKP6F3nMR"
            .parse()
            .unwrap();
        assert_eq!(
            from_seed,
            secret_key_from_phrase(NEP649_PHRASE, KeyType::MLDSA65).unwrap()
        );
        assert_eq!(
            from_seed.to_string().parse::<SecretKey>().unwrap(),
            from_seed
        );

        for wrong_length in [31, 33, 64] {
            let key = bs58::encode(vec![1; wrong_length]).into_string();
            assert!(format!("ml-dsa-65:{key}").parse::<SecretKey>().is_err());
        }
    }

    #[test]
    fn keys_generated_before_nep649_are_recoverable() {
        let recoverable = recoverable_handles(TEST_PHRASE);
        for handle in [
            "ed25519:6j4b6zUaty6fD1awqcGCCU9JYGCWYUgdJhQrzfZhqE25",
            "secp256k1:3rcYVfQ8TW4n79fsoQhrUHgXYV8tnn2E8Py7fjA5Q3iAgokHrjayyxqbH3urdxWTvfH5rJEK2zqAqgm7z5vSDHp2",
            "ml-dsa-65-hash:HzNtGCpGbDYR64hoXoyNN7tGsTTntTK5mjbyiXtjy53r",
        ] {
            assert!(recoverable.contains(&handle.to_string()), "{handle}");
        }
    }
}
