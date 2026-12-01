//! Small CoreFoundation helpers shared by the font and layout code.

use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, Type};

/// A dictionary of string keys to any CF value (font and string attributes).
pub(crate) type Dict = CFDictionary<CFString, CFType>;

/// Builds an immutable CF dictionary from key/value pairs.
pub(crate) fn dict(entries: &[(&CFString, &CFType)]) -> CFRetained<Dict> {
    let keys: Vec<&CFString> = entries.iter().map(|e| e.0).collect();
    let values: Vec<&CFType> = entries.iter().map(|e| e.1).collect();
    CFDictionary::from_slices(&keys, &values)
}

/// A dictionary whose keys and values are numbers (font variation settings).
pub(crate) fn number_dict(entries: &[(i64, f64)]) -> CFRetained<CFDictionary<CFNumber, CFNumber>> {
    let keys: Vec<CFRetained<CFNumber>> = entries.iter().map(|e| CFNumber::new_i64(e.0)).collect();
    let values: Vec<CFRetained<CFNumber>> =
        entries.iter().map(|e| CFNumber::new_f64(e.1)).collect();
    let key_refs: Vec<&CFNumber> = keys.iter().map(|k| &**k).collect();
    let value_refs: Vec<&CFNumber> = values.iter().map(|v| &**v).collect();
    CFDictionary::from_slices(&key_refs, &value_refs)
}

/// Views an untyped CF dictionary returned by CoreText as string-keyed.
pub(crate) fn string_keyed(d: CFRetained<CFDictionary>) -> CFRetained<Dict> {
    // SAFETY: CoreText attribute dictionaries use CFString keys and CF values.
    unsafe { CFRetained::cast_unchecked::<Dict>(d) }
}

/// Views an untyped CF dictionary as number-keyed (variation settings).
pub(crate) fn number_keyed(
    d: CFRetained<CFDictionary>,
) -> CFRetained<CFDictionary<CFNumber, CFNumber>> {
    // SAFETY: CoreText variation dictionaries map axis ids to values, both CFNumber.
    unsafe { CFRetained::cast_unchecked::<CFDictionary<CFNumber, CFNumber>>(d) }
}

/// Views an untyped CF array as holding `T`.
pub(crate) fn typed_array<T: objc2_core_foundation::Type>(
    a: CFRetained<CFArray>,
) -> CFRetained<CFArray<T>> {
    // SAFETY: the caller names the element type CoreText documents for this array.
    unsafe { CFRetained::cast_unchecked::<CFArray<T>>(a) }
}

/// The numeric value of a CF value that is a `CFNumber`.
pub(crate) fn as_f64(v: CFRetained<CFType>) -> Option<f64> {
    v.downcast::<CFNumber>().ok()?.as_f64()
}

/// Any CF object as a retained `CFType` (to store in attribute lists).
pub(crate) fn retained_type<T: AsRef<CFType>>(v: &T) -> CFRetained<CFType> {
    let t: &CFType = v.as_ref();
    t.retain()
}
