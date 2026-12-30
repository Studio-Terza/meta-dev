use serde::ser::{Impossible, Serialize, Serializer};

use crate::{Argument, Cause, Column, ColumnFailure};

#[derive(Debug)]
struct Writer;

impl Argument {
    pub fn written(column: &(impl Column + Serialize)) -> Result<Argument, ColumnFailure> {
        column.serialize(Writer)
    }
}

macro_rules! unstored {
    ($($scalar:ident($written:ty))+) => {
        $(fn $scalar(self, _written: $written) -> Result<Argument, ColumnFailure> {
            Err(ColumnFailure::Mistyped)
        })+
    };
}

impl Serializer for Writer {
    type Ok = Argument;
    type Error = ColumnFailure;
    type SerializeSeq = Impossible<Argument, ColumnFailure>;
    type SerializeTuple = Impossible<Argument, ColumnFailure>;
    type SerializeTupleStruct = Impossible<Argument, ColumnFailure>;
    type SerializeTupleVariant = Impossible<Argument, ColumnFailure>;
    type SerializeMap = Impossible<Argument, ColumnFailure>;
    type SerializeStruct = Impossible<Argument, ColumnFailure>;
    type SerializeStructVariant = Impossible<Argument, ColumnFailure>;

    fn serialize_i64(self, integer: i64) -> Result<Argument, ColumnFailure> {
        Ok(Argument::Integer(integer))
    }

    fn serialize_u32(self, integer: u32) -> Result<Argument, ColumnFailure> {
        Ok(Argument::Integer(i64::from(integer)))
    }

    fn serialize_u64(self, integer: u64) -> Result<Argument, ColumnFailure> {
        i64::try_from(integer).map(Argument::Integer).map_err(|large| ColumnFailure::Refused(Cause::told(&large)))
    }

    fn serialize_str(self, text: &str) -> Result<Argument, ColumnFailure> {
        Ok(Argument::Text(text.to_owned()))
    }

    unstored! {
        serialize_bool(bool)
        serialize_i8(i8)
        serialize_i16(i16)
        serialize_i32(i32)
        serialize_u8(u8)
        serialize_u16(u16)
        serialize_f32(f32)
        serialize_f64(f64)
        serialize_char(char)
        serialize_bytes(&[u8])
        serialize_unit_struct(&'static str)
    }

    fn serialize_none(self) -> Result<Argument, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }

    fn serialize_some<Held: Serialize + ?Sized>(self, _held: &Held) -> Result<Argument, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }

    fn serialize_unit(self) -> Result<Argument, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
    ) -> Result<Argument, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }

    fn serialize_newtype_struct<Held: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _held: &Held,
    ) -> Result<Argument, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }

    fn serialize_newtype_variant<Held: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _held: &Held,
    ) -> Result<Argument, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }

    fn serialize_seq(self, _length: Option<usize>) -> Result<Self::SerializeSeq, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }

    fn serialize_tuple(self, _length: usize) -> Result<Self::SerializeTuple, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _length: usize,
    ) -> Result<Self::SerializeTupleStruct, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _length: usize,
    ) -> Result<Self::SerializeTupleVariant, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }

    fn serialize_map(self, _length: Option<usize>) -> Result<Self::SerializeMap, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }

    fn serialize_struct(self, _name: &'static str, _length: usize) -> Result<Self::SerializeStruct, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _length: usize,
    ) -> Result<Self::SerializeStructVariant, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }
}
