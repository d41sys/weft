//! Fields that shape what is typed: a pattern of the app's own, cards, phone numbers, account
//! numbers, network addresses, numbers with units, tokens and limits.

mod address;
mod autowidth;
mod card;
mod checks;
mod iban;
mod limited;
mod mask;
mod masked_input;
mod phone;
mod scrub;
mod search;
mod shaped;
mod token;
mod unit;

pub use address::AddressField;
pub use autowidth::AutoWidthInput;
pub use card::{CardField, CardLabels, CardModel, CardPart};
pub use checks::{
    AddressKind, CardKind, IBAN_LENGTHS, address_version, card_kind, card_kinds, expiry_ok,
    iban_ok, luhn,
};
pub use iban::IbanField;
pub use limited::{LimitLabels, LimitedTextArea};
pub use mask::InputMask;
pub use masked_input::MaskedInput;
pub use phone::{Country, PhoneField, PhoneModel, dial_codes, split_international};
pub use scrub::ScrubNumber;
pub use search::{ExpandingSearch, ExpandingSearchLabels, ExpandingSearchModel};
pub use shaped::MaskedModel;
pub use token::{TokenInput, TokenInputModel};
pub use unit::{Unit, UnitConvert, UnitInput, UnitModel};
