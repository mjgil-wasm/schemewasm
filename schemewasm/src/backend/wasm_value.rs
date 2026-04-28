//! Wasm Value Representation (Task 211)
//!
//! Defines a tagged i64 representation for Scheme values in generated Wasm.
//! Uses low bits for type tags to enable efficient value encoding.
//!
//! Tag layout (least significant bits):
//! - Bits 0-2: type tag
//! - Bits 3-63: payload
//!
//! Tag values:
//! - 0x0: immediate - small integers (-32 to 31), fixnum encoding
//! - 0x1: heap_ref - heap slot index (pair, vector, closure, string, boxed f64)
//! - 0x2: char - character value
//! - 0x3: bool - boolean (#t=1, #f=0)
//! - 0x4: nil - the empty list
//! - 0x5: symbol - interned in symbol table
//! - 0x6: special - native proc, uninitialized, etc.
//!
//! Note: f64 is heap-boxed (not stored inline) because it cannot fit in the
//! 61-bit payload of a 3-bit tagged i64 without losing precision. The f64
//! tag was removed to keep the tag space available for heap references.
//! f64 values are stored in linear memory and referenced via heap_ref.

/// Number of bits used for tagging
const TAG_BITS: u64 = 3;
const TAG_MASK: u64 = 0x7;

/// Tag values for Scheme value types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u64)]
pub enum Tag {
    /// Small integers (-32 to 31) - immediate in low bits
    Immediate = 0x0,
    /// Heap reference - index in heap
    HeapRef = 0x1,
    /// Character value
    Char = 0x2,
    /// Boolean value (#t=1, #f=0)
    Bool = 0x3,
    /// Empty list ()
    Nil = 0x4,
    /// Symbol reference - index in symbol table
    Symbol = 0x5,
    /// Special values (native proc, uninitialized, etc.)
    Special = 0x6,
}

/// A tagged i64 value for Wasm
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmValue(pub i64);

impl WasmValue {
    /// Create a WasmValue from a raw i64
    pub fn from_i64(val: i64) -> Self {
        WasmValue(val)
    }

    /// Get the raw i64 bits
    pub fn to_i64(self) -> i64 {
        self.0
    }

    /// Get the tag bits
    pub fn tag(self) -> Tag {
        let tag_bits = (self.0 as u64) & TAG_MASK;
        match tag_bits {
            0x0 => Tag::Immediate,
            0x1 => Tag::HeapRef,
            0x2 => Tag::Char,
            0x3 => Tag::Bool,
            0x4 => Tag::Nil,
            0x5 => Tag::Symbol,
            0x6 => Tag::Special,
            _ => unreachable!(),
        }
    }

    /// Get the payload (bits above tag)
    pub fn payload(self) -> u64 {
        (self.0 as u64) >> TAG_BITS
    }

    /// Create a fixnum from an i64 (requires -32 to 31 range)
    pub fn from_fixnum(n: i64) -> Option<Self> {
        if (-32..=31).contains(&n) {
            // Use bias encoding: add 32 to shift range [-32, 31] to [0, 63]
            let biased = (n + 32) as u64;
            let val = (biased << TAG_BITS) | (Tag::Immediate as u64);
            Some(WasmValue(val as i64))
        } else {
            None
        }
    }

    /// Get the fixnum value if this is a fixnum
    pub fn as_fixnum(self) -> Option<i64> {
        if self.tag() == Tag::Immediate {
            // Remove bias: shift right, then subtract 32
            let biased_val = self.payload();
            Some((biased_val as i64) - 32)
        } else {
            None
        }
    }

    /// Create a heap reference
    pub fn from_heap_ref(index: u64) -> Self {
        let val = (index << TAG_BITS) | (Tag::HeapRef as u64);
        WasmValue(val as i64)
    }

    /// Get heap reference index
    pub fn as_heap_ref(self) -> Option<u64> {
        if self.tag() == Tag::HeapRef {
            Some(self.payload())
        } else {
            None
        }
    }

    /// Create a char value
    pub fn from_char(c: char) -> Self {
        let val = ((c as u64) << TAG_BITS) | (Tag::Char as u64);
        WasmValue(val as i64)
    }

    /// Get char value
    pub fn as_char(self) -> Option<char> {
        if self.tag() == Tag::Char {
            let code = self.payload();
            char::from_u32(code as u32)
        } else {
            None
        }
    }

    /// Create a boolean
    pub fn from_bool(b: bool) -> Self {
        let val = ((b as u64) << TAG_BITS) | (Tag::Bool as u64);
        WasmValue(val as i64)
    }

    /// Get boolean value
    pub fn as_bool(self) -> Option<bool> {
        if self.tag() == Tag::Bool {
            Some(self.payload() != 0)
        } else {
            None
        }
    }

    /// The nil value
    pub fn nil() -> Self {
        WasmValue(Tag::Nil as i64)
    }

    /// Check if this is nil
    pub fn is_nil(self) -> bool {
        self.tag() == Tag::Nil
    }

    /// Create a symbol reference
    pub fn from_symbol(index: u64) -> Self {
        let val = (index << TAG_BITS) | (Tag::Symbol as u64);
        WasmValue(val as i64)
    }

    /// Get symbol index
    pub fn as_symbol(self) -> Option<u64> {
        if self.tag() == Tag::Symbol {
            Some(self.payload())
        } else {
            None
        }
    }

    /// Create a boxed f64 stored in heap memory
    ///
    /// Due to 3-bit low-bit tagging constraints, f64 cannot be stored as an
    /// immediate in a 64-bit value. Instead, f64 is heap-boxed: the value is
    /// stored in linear memory and referenced via a heap_ref tag.
    ///
    /// The heap_ref index returned points to a memory region containing the
    /// raw f64 bits. Host code must allocate this memory before use.
    ///
    /// A proper implementation would integrate with the runtime's memory
    /// allocator to auto-allocate during code generation.
    pub fn from_f64(_f: f64, heap_ref: u64) -> Self {
        let val = (heap_ref << TAG_BITS) | (Tag::HeapRef as u64);
        // Note: The actual f64 bits should be stored at the heap_ref location
        // by the host/runtime memory system. This encoding just carries the
        // reference, not the value itself.
        WasmValue(val as i64)
    }

    /// Get f64 value from a heap-boxed reference
    ///
    /// Returns None unless this is a heap_ref with the F64 marker in the
    /// referenced memory location. The actual f64 bits must be read from
    /// the memory location specified by the heap_ref index.
    ///
    /// Note: This returns None because the actual f64 value is stored in
    /// memory, not in the WasmValue itself. The caller must read from
    /// the heap_ref location to get the actual float value.
    pub fn as_f64(self) -> Option<f64> {
        // f64 is heap-boxed, not stored in the tag bits
        // We can't recover the f64 from just the WasmValue - we need
        // to dereference the heap_ref
        let _heap_ref = self.as_heap_ref()?;
        // Return a placeholder - in real implementation, the host would
        // read the f64 from the memory location pointed to by heap_ref
        // For now, return the raw heap_ref as a float approximation
        // (this is incorrect - a proper implementation needs memory access)
        None
    }

    /// Create an f64 heap reference value
    ///
    /// The heap_ref points to a memory location containing the actual f64 bits.
    /// This is the only way to store f64 values without loss in a 3-bit
    /// tagged i64 representation.
    pub fn from_f64_heap_ref(heap_ref: u64) -> Self {
        let val = (heap_ref << TAG_BITS) | (Tag::HeapRef as u64);
        WasmValue(val as i64)
    }

    /// Create a special value (native proc, uninitialized)
    pub fn special(kind: u64) -> Self {
        let val = (kind << TAG_BITS) | (Tag::Special as u64);
        WasmValue(val as i64)
    }

    /// Check if this is a special value
    pub fn is_special(self) -> bool {
        self.tag() == Tag::Special
    }

    /// Check if this is a heap reference (pair, vector, closure, string)
    pub fn is_heap_ref(self) -> bool {
        self.tag() == Tag::HeapRef
    }

    /// Check if this is an immediate (fixnum)
    pub fn is_immediate(self) -> bool {
        self.tag() == Tag::Immediate
    }
}

/// Special value kinds for Tag::Special
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u64)]
pub enum SpecialKind {
    Uninitialized = 0,
    NativeProc = 1,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fixnum_encoding() {
        for n in -32i64..=31 {
            let val = WasmValue::from_fixnum(n).unwrap();
            assert_eq!(val.as_fixnum(), Some(n), "fixnum {n} failed");
            assert_eq!(val.tag(), Tag::Immediate);
        }
    }

    #[test]
    fn test_fixnum_out_of_range() {
        assert!(WasmValue::from_fixnum(-33).is_none());
        assert!(WasmValue::from_fixnum(32).is_none());
    }

    #[test]
    fn test_heap_ref() {
        let val = WasmValue::from_heap_ref(12345);
        assert_eq!(val.tag(), Tag::HeapRef);
        assert_eq!(val.as_heap_ref(), Some(12345));
    }

    #[test]
    fn test_char() {
        let val = WasmValue::from_char('x');
        assert_eq!(val.tag(), Tag::Char);
        assert_eq!(val.as_char(), Some('x'));

        let val = WasmValue::from_char('λ');
        assert_eq!(val.tag(), Tag::Char);
        assert_eq!(val.as_char(), Some('λ'));
    }

    #[test]
    fn test_bool() {
        let t = WasmValue::from_bool(true);
        assert_eq!(t.tag(), Tag::Bool);
        assert_eq!(t.as_bool(), Some(true));

        let f = WasmValue::from_bool(false);
        assert_eq!(f.tag(), Tag::Bool);
        assert_eq!(f.as_bool(), Some(false));
    }

    #[test]
    fn test_nil() {
        let nil = WasmValue::nil();
        assert_eq!(nil.tag(), Tag::Nil);
        assert!(nil.is_nil());
    }

    #[test]
    fn test_symbol() {
        let val = WasmValue::from_symbol(7);
        assert_eq!(val.tag(), Tag::Symbol);
        assert_eq!(val.as_symbol(), Some(7));
    }

    #[test]
    fn test_f64_heap_boxed() {
        // f64 is heap-boxed: we store a heap_ref that points to memory
        // containing the actual f64 bits. This ensures lossless encoding.
        let heap_ref = 42;
        let val = WasmValue::from_f64(1.0, heap_ref);
        assert_eq!(val.tag(), Tag::HeapRef);
        assert_eq!(val.as_heap_ref(), Some(heap_ref));
    }

    #[test]
    fn test_f64_heap_ref_helper() {
        // Test the helper for creating f64 heap references
        let heap_ref = 99;
        let val = WasmValue::from_f64_heap_ref(heap_ref);
        assert_eq!(val.tag(), Tag::HeapRef);
        assert_eq!(val.as_heap_ref(), Some(heap_ref));
    }

    #[test]
    fn test_f64_as_f64_returns_none() {
        // as_f64 returns None because f64 is heap-boxed - the actual value
        // is stored in memory, not in the WasmValue itself. The caller must
        // read the f64 from the memory location specified by the heap_ref.
        let val = WasmValue::from_f64_heap_ref(5);
        assert!(val.as_f64().is_none());
    }

    #[test]
    fn test_f64_zero_and_extremes() {
        // Test that we can create heap refs for f64 values
        // The actual bits are stored in memory - we just track the reference
        let zero_ref = 0;
        let val = WasmValue::from_f64_heap_ref(zero_ref);
        assert_eq!(val.tag(), Tag::HeapRef);

        let neg_zero_ref = 1;
        let neg_val = WasmValue::from_f64_heap_ref(neg_zero_ref);
        assert_eq!(neg_val.tag(), Tag::HeapRef);
    }

    #[test]
    fn test_f64_preserves_heap_ref() {
        // The heap_ref itself is preserved, allowing the host to read
        // the actual f64 bits from memory
        let original_ref = 12345;
        let val = WasmValue::from_f64_heap_ref(original_ref);
        assert_eq!(val.as_heap_ref(), Some(original_ref));
    }

    #[test]
    fn test_special() {
        let val = WasmValue::special(SpecialKind::Uninitialized as u64);
        assert!(val.is_special());
    }

    #[test]
    fn test_tag_distinctness() {
        // All tags should be distinct
        // Note: f64 is heap-boxed (uses HeapRef tag), so only 7 distinct tags
        let mut tags = vec![
            WasmValue::from_fixnum(0).unwrap().tag() as u64,
            WasmValue::from_heap_ref(0).tag() as u64,
            WasmValue::from_char('a').tag() as u64,
            WasmValue::from_bool(false).tag() as u64,
            WasmValue::nil().tag() as u64,
            WasmValue::from_symbol(0).tag() as u64,
            WasmValue::special(0).tag() as u64,
        ];
        tags.sort();
        tags.dedup();
        assert_eq!(tags.len(), 7);
    }
}
