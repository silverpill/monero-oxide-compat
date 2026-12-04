//! Hash functions and types.

use fixed_hash::construct_fixed_hash;
use serde::{Deserialize, Serialize};

const HASH_SIZE: usize = 32;

construct_fixed_hash!(
    /// Result of the Keccak-256 hashing function.
    #[derive(Deserialize, Serialize)]
    pub struct Hash(HASH_SIZE);
);

#[cfg(test)]
mod test {
    use super::*;
    use monero::Hash as LegacyHash;
    use std::str::FromStr;

    #[test]
    fn test_hash_ser() {
        let hex = "2d0ad2566627b50cd45125e89e963433b212b368cd2d91662c44813ba9ec90c2";
        let hash = Hash::from_str(hex).unwrap();
        assert!(hash.to_string().starts_with("0x2d0a"));
        assert_eq!(format!("{hash:x}"), hex);
    }

    #[test]
    fn test_from_low_u64_be() {
        let input = 123;
        let hash = Hash::from_low_u64_be(input);
        let legacy_hash = LegacyHash::from_low_u64_be(input);
        assert_eq!(hash.0, legacy_hash.0);
    }
}
