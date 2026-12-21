//! Monero addresses types and helper functions.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::str::FromStr;

use fixed_hash::construct_fixed_hash;
use monero_wallet::address::{
    AddressType as OxideAddressType, MoneroAddress as OxideAddress, Network,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as DeserializerError};

use crate::util::key::{KeyPair, PublicKey};

pub use monero_wallet::address::AddressError as Error;

const PAYMENT_ID_SIZE: usize = 8;

construct_fixed_hash! {
    /// Short Payment Id for integrated address, a fixed 8-bytes array.
    pub struct PaymentId(PAYMENT_ID_SIZE);
}

/// Address type: standard, integrated, or sub-address.
///
/// AddressType implements [`Default`] and returns [`AddressType::Standard`].
#[derive(Default, Debug, PartialEq, Eq, Hash, Clone, Copy)]
pub enum AddressType {
    /// Standard address.
    #[default]
    Standard,
    /// Address with a short 8 bytes payment id.
    Integrated(PaymentId),
    /// Sub-address.
    SubAddress,
    /// Featured address (`monero-oxide` only)
    Featured {
        /// If this address is a subaddress.
        subaddress: bool,
        /// The payment ID associated with this address.
        payment_id: Option<PaymentId>,
        /// If this address is guaranteed.
        ///
        /// A guaranteed address is one where any outputs scanned to it are guaranteed to be spendable
        /// under the hardness of various cryptographic problems (which are assumed hard). This is via
        /// a modified shared-key derivation which eliminates the burning bug.
        guaranteed: bool,
    },
}

impl AddressType {
    /// Returns `monero_address::AddressType`
    pub fn to_oxide(self) -> OxideAddressType {
        match self {
            Self::Standard => OxideAddressType::Legacy,
            Self::Integrated(payment_id) => OxideAddressType::LegacyIntegrated(payment_id.into()),
            Self::SubAddress => OxideAddressType::Subaddress,
            Self::Featured {
                subaddress,
                payment_id,
                guaranteed,
            } => OxideAddressType::Featured {
                subaddress,
                payment_id: payment_id.map(|id| id.into()),
                guaranteed,
            },
        }
    }
}

impl From<OxideAddressType> for AddressType {
    fn from(address_type: OxideAddressType) -> Self {
        match address_type {
            OxideAddressType::Legacy => Self::Standard,
            OxideAddressType::LegacyIntegrated(bytes) => Self::Integrated(bytes.into()),
            OxideAddressType::Subaddress => Self::SubAddress,
            OxideAddressType::Featured {
                subaddress,
                payment_id,
                guaranteed,
            } => Self::Featured {
                subaddress,
                payment_id: payment_id.map(PaymentId),
                guaranteed,
            },
        }
    }
}

/// A complete Monero typed address valid for a specific network.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Address(pub(crate) OxideAddress);

impl Address {
    /// Create a standard address which is valid on the given network.
    pub fn standard(network: Network, public_spend: PublicKey, public_view: PublicKey) -> Self {
        let oxide_address = OxideAddress::new(
            network,
            OxideAddressType::Legacy, // Standard
            public_spend.0,
            public_view.0,
        );
        Self(oxide_address)
    }

    /// Create an address with an integrated payment id which is valid on the given network.
    pub fn integrated(
        network: Network,
        public_spend: PublicKey,
        public_view: PublicKey,
        payment_id: PaymentId,
    ) -> Address {
        let oxide_address = OxideAddress::new(
            network,
            OxideAddressType::LegacyIntegrated(payment_id.0),
            public_spend.0,
            public_view.0,
        );
        Self(oxide_address)
    }

    /// Create a standard address from a view pair which is valid on the given network.
    pub fn from_keypair(network: Network, keys: &KeyPair) -> Self {
        let public_spend = PublicKey::from_private_key(&keys.spend);
        let public_view = PublicKey::from_private_key(&keys.view);
        Self::standard(network, public_spend, public_view)
    }

    /// The network on which the address is valid and should be used.
    pub fn network(&self) -> Network {
        self.0.network()
    }

    /// Returns address type
    pub fn addr_type(&self) -> AddressType {
        AddressType::from(*self.0.kind())
    }

    pub fn public_spend(&self) -> PublicKey {
        PublicKey(self.0.spend())
    }

    pub fn public_view(&self) -> PublicKey {
        PublicKey(self.0.view())
    }

    /// Returns `monero_address::MoneroAddress`
    pub fn as_oxide(&self) -> &OxideAddress {
        &self.0
    }
}

impl fmt::Display for Address {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl FromStr for Address {
    type Err = Error;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let oxide_address = OxideAddress::from_str_with_unchecked_network(value)?;
        Ok(Self(oxide_address))
    }
}

impl<'de> Deserialize<'de> for Address {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let address_str: String = Deserialize::deserialize(deserializer)?;
        let address = OxideAddress::from_str_with_unchecked_network(&address_str)
            .map_err(DeserializerError::custom)?;
        Ok(Self(address))
    }
}

impl Serialize for Address {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let address_str = self.0.to_string();
        serializer.serialize_str(&address_str)
    }
}

// TODO: https://github.com/monero-oxide/monero-oxide/issues/158
impl Hash for Address {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_string().hash(state);
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_payment_id_ser() {
        let hex = "2d0ad2566627b50c";
        let hash = PaymentId::from_str(hex).unwrap();
        assert!(hash.to_string().starts_with("0x2d0a"));
    }

    #[test]
    fn address_type_conversion() {
        let standard = AddressType::Standard;
        assert_eq!(AddressType::from(standard.to_oxide()), standard);
        let integrated = AddressType::Integrated(PaymentId::zero());
        assert_eq!(AddressType::from(integrated.to_oxide()), integrated);
    }

    // Copied from monero-rs
    #[test]
    fn deserialize_address() {
        let pub_spend = PublicKey::from_slice(&[
            226, 187, 17, 117, 6, 188, 105, 177, 58, 207, 205, 42, 205, 229, 251, 129, 118, 253,
            21, 245, 49, 67, 36, 75, 62, 12, 80, 90, 244, 194, 108, 210,
        ])
        .unwrap();
        let pub_view = PublicKey::from_slice(&[
            220, 115, 195, 55, 189, 88, 136, 78, 63, 32, 41, 33, 168, 205, 245, 3, 139, 234, 109,
            64, 198, 179, 53, 108, 247, 77, 183, 25, 172, 59, 113, 115,
        ])
        .unwrap();

        let address = "4ADT1BtbxqEWeMKp9GgPr2NeyJXXtNxvoDawpyA4WpzFcGcoHUvXeijE66DNfohE9r1bQYaBiQjEtKE7CtkTdLwiDznFzra";
        let add = Address::from_str(address);
        assert_eq!(
            Ok(Address::standard(Network::Mainnet, pub_spend, pub_view)),
            add
        );
    }

    // Copied from monero-rs
    #[test]
    fn deserialize_integrated_address() {
        let pub_spend = PublicKey::from_slice(&[
            17, 81, 127, 230, 166, 35, 81, 36, 161, 94, 154, 206, 60, 98, 195, 62, 12, 11, 234,
            133, 228, 196, 77, 3, 68, 188, 84, 78, 94, 109, 238, 44,
        ])
        .unwrap();
        let pub_view = PublicKey::from_slice(&[
            115, 212, 211, 204, 198, 30, 73, 70, 235, 52, 160, 200, 39, 215, 134, 239, 249, 129,
            47, 156, 14, 116, 18, 191, 112, 207, 139, 208, 54, 59, 92, 115,
        ])
        .unwrap();
        let payment_id = PaymentId([88, 118, 184, 183, 41, 150, 255, 151]);

        let address = "4Byr22j9M2878Mtyb3fEPcBNwBZf5EXqn1Yi6VzR46618SFBrYysab2Cs1474CVDbsh94AJq7vuV3Z2DRq4zLcY3LHzo1Nbv3d8J6VhvCV";
        let add = Address::from_str(address);
        assert_eq!(
            Ok(Address::integrated(
                Network::Mainnet,
                pub_spend,
                pub_view,
                payment_id
            )),
            add
        );
    }
}
