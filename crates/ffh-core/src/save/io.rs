//! The binary encoding of saved games: [`Writer`] / [`Reader`] and the [`Persist`] trait with
//! its implementations for primitives and containers.
//!
//! Encoding (all little-endian):
//! - `u8`, `bool` (0/1): one byte;
//! - `u16`, `u32`, `u64`, `usize`: LEB128 varint; `i32`, `i64`: zigzag + LEB128 (most game
//!   integers are small or zero, so arrays of counters stay compact);
//! - `String`: byte length (varint) + UTF-8 bytes;
//! - `Option<T>`: tag byte (0 = None, 1 = Some) + value;
//! - `Vec<T>`, `IdxVec<I, T>`, `BTreeMap<K, V>` (in key order): length (varint) + elements;
//! - `[T; N]`: the `N` elements (no length: `N` is fixed by the code; the save header's
//!   layout fingerprint covers the enum-sized constants);
//! - tuples: the fields in order; structs: the fields in declaration order ([`persist_struct!`]);
//! - typed indices and entity ids: their inner integer.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use ffh_data::{Idx, IdxVec};

use super::LoadError;
use crate::slab::Slab;

/// Appends the encoding of values to a byte buffer.
#[derive(Default)]
pub struct Writer {
    pub(crate) buf: Vec<u8>,
    /// The format to write, for migration fixtures: 0 is the current one.
    #[cfg(test)]
    pub(super) legacy: u32,
}

impl Writer {
    /// Whether the format this writes has no type of number `i` in the tables by `I` yet
    /// ([`types_added`]).
    fn legacy_lacks<I: 'static>(&self, i: usize) -> bool {
        // (Back through the additions: each position is in the table as that one left it.)
        let mut i = with_the_gone::<I>(i, |v| self.before(v));
        for &(v, at, n) in types_added::<I>().iter().rev() {
            if !self.before(v) {
                continue;
            }
            if (at..at + n).contains(&i) {
                return true;
            }
            if i >= at + n {
                i -= n;
            }
        }
        false
    }

    /// Whether this writes a format older than `version` (a migration fixture's).
    #[inline]
    pub(crate) fn before(&self, _version: u32) -> bool {
        #[cfg(test)]
        return self.legacy != 0 && self.legacy < _version;
        #[cfg(not(test))]
        false
    }

    pub fn new() -> Writer {
        Writer::default()
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    #[inline]
    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn bytes(&mut self, v: &[u8]) {
        self.buf.extend_from_slice(v);
    }

    /// LEB128 varint.
    #[inline]
    pub fn varint(&mut self, mut v: u64) {
        while v >= 0x80 {
            self.buf.push((v as u8) | 0x80);
            v >>= 7;
        }
        self.buf.push(v as u8);
    }

    /// Zigzag + LEB128 varint.
    #[inline]
    pub fn varint_signed(&mut self, v: i64) {
        self.varint(((v << 1) ^ (v >> 63)) as u64);
    }

    pub fn len(&mut self, n: usize) {
        self.varint(n as u64);
    }
}

/// Reads values back from a byte slice; every read fails cleanly (no panic) on truncated or
/// malformed input.
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
    pub(super) version: u32,
}

impl<'a> Reader<'a> {
    /// Whether the save is of a format older than `version`.
    #[inline]
    pub(crate) fn before(&self, version: u32) -> bool {
        self.version < version
    }

    pub fn new(buf: &'a [u8]) -> Reader<'a> {
        Reader { buf, pos: 0, version: super::FORMAT_VERSION }
    }

    /// Bytes not read yet.
    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    #[inline]
    pub fn u8(&mut self) -> Result<u8, LoadError> {
        let b = *self.buf.get(self.pos).ok_or(LoadError::Truncated)?;
        self.pos += 1;
        Ok(b)
    }

    /// The next byte, not read yet.
    pub(crate) fn peek(&self) -> Option<u8> {
        self.buf.get(self.pos).copied()
    }

    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8], LoadError> {
        if n > self.remaining() {
            return Err(LoadError::Truncated);
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    #[inline]
    pub fn varint(&mut self) -> Result<u64, LoadError> {
        let mut v: u64 = 0;
        let mut shift = 0;
        loop {
            let b = self.u8()?;
            if shift == 63 && b > 1 {
                return Err(LoadError::Corrupt("varint overflow".into()));
            }
            v |= ((b & 0x7f) as u64) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
            shift += 7;
            if shift > 63 {
                return Err(LoadError::Corrupt("varint too long".into()));
            }
        }
    }

    #[inline]
    pub fn varint_signed(&mut self) -> Result<i64, LoadError> {
        let u = self.varint()?;
        Ok(((u >> 1) as i64) ^ -((u & 1) as i64))
    }

    /// A length prefix. Every encoded element takes at least one byte, so a length larger than
    /// the rest of the input is corrupt.
    pub fn len(&mut self) -> Result<usize, LoadError> {
        let n = self.varint()?;
        if n > self.remaining() as u64 {
            return Err(LoadError::Corrupt(format!("length {n} exceeds the remaining {} bytes", self.remaining())));
        }
        Ok(n as usize)
    }
}

/// A value that can be written to and read back from a saved game.
///
/// Struct implementations (see [`persist_struct!`]) destructure the struct exhaustively, so
/// adding a field to a saved struct fails to compile until the save code handles it.
///
/// The same lists grow the game state when a player is added mid-game
/// (`Game::add_player_slot`): [`Persist::grow`] lengthens every per-player
/// (`IdxVec<PlayerId, _>`) and per-team (`IdxVec<TeamId, _>`) array reachable from a value, so a
/// per-player field added to a saved struct is grown with no further code.
pub trait Persist: Sized {
    fn write(&self, w: &mut Writer);
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError>;

    /// An element of a list: `None` for one of a kind the game no longer has (read past, and left
    /// out; `persist_enum!`'s `gone`).
    #[inline]
    fn read_item(r: &mut Reader<'_>) -> Result<Option<Self>, LoadError> {
        Self::read(r).map(Some)
    }

    /// Grows every per-player and per-team array in this value to `slots` (the game's new
    /// numbers of player and team slots); the new entries are [`Persist::fresh`]. An empty array
    /// is storage not sized yet (a placeholder) and stays empty. Leaves (numbers, ids, strings)
    /// have nothing to grow.
    #[inline]
    fn grow(&mut self, _slots: &Slots) {}

    /// The value of a new entry of a grown per-player or per-team array: zero, `false`, `None`,
    /// empty; an array by an info type gets the length of `like`'s (an existing entry of the same
    /// array). `None` for a type that is no such entry (the growth then panics: give the type a
    /// `fresh`).
    #[inline]
    fn fresh(_like: Option<&Self>) -> Option<Self> {
        None
    }
}

/// The numbers of player and team slots a game's per-player and per-team arrays are grown to
/// ([`Persist::grow`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Slots {
    pub players: usize,
    pub teams: usize,
}

/// `Persist` for a struct with named fields, written in the order listed (keep it the
/// declaration order). `write` destructures the struct with no `..` and `read` builds it with
/// a struct literal, so a field missing from the list is a compile error. `[before 103: u8] f`:
/// formats before 103 had a field here, of that type, that is gone; it is read and dropped.
macro_rules! persist_field_write {
    ($f:expr, $w:expr,) => {
        $crate::save::Persist::write($f, $w);
    };
    ($f:expr, $w:expr, $s:literal) => {
        if !$w.before($s) {
            $crate::save::Persist::write($f, $w);
        }
    };
}
pub(crate) use persist_field_write;

macro_rules! persist_field_read {
    ($r:expr,) => {
        $crate::save::Persist::read($r)?
    };
    ($r:expr, $s:literal) => {
        if $r.before($s) { Default::default() } else { $crate::save::Persist::read($r)? }
    };
}
pub(crate) use persist_field_read;

macro_rules! persist_struct {
    ($t:ident { $($([before $v:literal : $old:ty])* $([since $s:literal])? $f:ident),* $(,)? }) => {
        impl $crate::save::Persist for $t {
            fn write(&self, w: &mut $crate::save::Writer) {
                let $t { $($f),* } = self;
                $(
                    $( if w.before($v) {
                        $crate::save::Persist::write(&<$old>::default(), w);
                    } )*
                    $crate::save::io::persist_field_write!($f, w, $($s)?);
                )*
            }
            fn read(r: &mut $crate::save::Reader<'_>) -> Result<Self, $crate::save::LoadError> {
                // Struct literal fields are evaluated in the order written.
                Ok($t { $($f: {
                    $( if r.before($v) {
                        <$old as $crate::save::Persist>::read(r)?;
                    } )*
                    $crate::save::io::persist_field_read!(r, $($s)?)
                }),* })
            }
            fn grow(&mut self, slots: &$crate::save::Slots) {
                let $t { $($f),* } = self;
                $( $crate::save::Persist::grow($f, slots); )*
            }
        }
    };
}
pub(crate) use persist_struct;

/// `Persist` for single-field tuple structs (`struct UnitId(pub u32)`): the inner value.
macro_rules! persist_newtype {
    ($($t:ident),* $(,)?) => {$(
        impl $crate::save::Persist for $t {
            #[inline]
            fn write(&self, w: &mut $crate::save::Writer) {
                let $t(v) = self;
                $crate::save::Persist::write(v, w);
            }
            #[inline]
            fn read(r: &mut $crate::save::Reader<'_>) -> Result<Self, $crate::save::LoadError> {
                Ok($t($crate::save::Persist::read(r)?))
            }
        }
    )*};
}
pub(crate) use persist_newtype;

/// `Persist` for an enum: a tag byte, then the variant's fields in the order listed. Each variant
/// is `tag => Variant`, `tag => Variant(a, b)` (tuple fields, named for the macro) or
/// `tag => Variant { a, b }`; `write` matches exhaustively, so a new variant fails to compile
/// until it is listed. Tags are the encoding: never reuse one for another variant.
macro_rules! persist_enum {
    ($t:ident { $( $tag:literal => $v:ident $( ( $($tf:ident),* ) )? $( { $($sf:ident),* } )? ),* $(,)? } $(gone before $gv:literal: $gtag:literal => $old:ty)?) => {
        impl $crate::save::Persist for $t {
            $(
                fn read_item(r: &mut $crate::save::Reader<'_>) -> Result<Option<Self>, $crate::save::LoadError> {
                    if r.before($gv) && r.peek() == Some($gtag) {
                        r.u8()?;
                        <$old as $crate::save::Persist>::read(r)?;
                        return Ok(None);
                    }
                    <Self as $crate::save::Persist>::read(r).map(Some)
                }
            )?
            fn write(&self, w: &mut $crate::save::Writer) {
                match self {
                    $( $t::$v $( ( $($tf),* ) )? $( { $($sf),* } )? => {
                        w.u8($tag);
                        $( $( $crate::save::Persist::write($tf, w); )* )?
                        $( $( $crate::save::Persist::write($sf, w); )* )?
                    } )*
                }
            }
            fn read(r: &mut $crate::save::Reader<'_>) -> Result<Self, $crate::save::LoadError> {
                // Tuple arguments and struct literal fields are evaluated in the order written.
                match r.u8()? {
                    $( $tag => Ok($t::$v $( ( $( { let $tf = $crate::save::Persist::read(r)?; $tf } ),* ) )? $( { $($sf: $crate::save::Persist::read(r)?),* } )?), )*
                    b => Err($crate::save::LoadError::Corrupt(format!("{} tag {b}", stringify!($t)))),
                }
            }
            #[allow(unused_variables)]
            fn grow(&mut self, slots: &$crate::save::Slots) {
                match self {
                    $( $t::$v $( ( $($tf),* ) )? $( { $($sf),* } )? => {
                        $( $( $crate::save::Persist::grow($tf, slots); )* )?
                        $( $( $crate::save::Persist::grow($sf, slots); )* )?
                    } )*
                }
            }
        }
    };
}
pub(crate) use persist_enum;

// ---- primitives ----

impl Persist for u8 {
    #[inline]
    fn write(&self, w: &mut Writer) {
        w.u8(*self);
    }
    #[inline]
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        r.u8()
    }
    #[inline]
    fn fresh(_: Option<&Self>) -> Option<Self> {
        Some(0)
    }
}

impl Persist for bool {
    #[inline]
    fn write(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    #[inline]
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        match r.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            b => Err(LoadError::Corrupt(format!("bool byte {b}"))),
        }
    }
    #[inline]
    fn fresh(_: Option<&Self>) -> Option<Self> {
        Some(false)
    }
}

macro_rules! persist_unsigned {
    ($($t:ty),*) => {$(
        impl Persist for $t {
            #[inline]
            fn write(&self, w: &mut Writer) {
                w.varint(*self as u64);
            }
            #[inline]
            fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
                let v = r.varint()?;
                <$t>::try_from(v).map_err(|_| LoadError::Corrupt(format!("{v} out of range for {}", stringify!($t))))
            }
            #[inline]
            fn fresh(_: Option<&Self>) -> Option<Self> {
                Some(0)
            }
        }
    )*};
}
persist_unsigned!(u16, u32, u64, usize);

macro_rules! persist_signed {
    ($($t:ty),*) => {$(
        impl Persist for $t {
            #[inline]
            fn write(&self, w: &mut Writer) {
                w.varint_signed(*self as i64);
            }
            #[inline]
            fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
                let v = r.varint_signed()?;
                <$t>::try_from(v).map_err(|_| LoadError::Corrupt(format!("{v} out of range for {}", stringify!($t))))
            }
            #[inline]
            fn fresh(_: Option<&Self>) -> Option<Self> {
                Some(0)
            }
        }
    )*};
}
persist_signed!(i32, i64);

impl Persist for String {
    fn write(&self, w: &mut Writer) {
        w.len(self.len());
        w.bytes(self.as_bytes());
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        let n = r.len()?;
        let b = r.bytes(n)?;
        String::from_utf8(b.to_vec()).map_err(|_| LoadError::Corrupt("string is not UTF-8".into()))
    }
    fn fresh(_: Option<&Self>) -> Option<Self> {
        Some(String::new())
    }
}

// ---- containers ----

impl<T: Persist> Persist for Option<T> {
    #[inline]
    fn write(&self, w: &mut Writer) {
        match self {
            None => w.u8(0),
            Some(v) => {
                w.u8(1);
                v.write(w);
            }
        }
    }
    #[inline]
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        match r.u8()? {
            0 => Ok(None),
            1 => Ok(Some(T::read(r)?)),
            b => Err(LoadError::Corrupt(format!("option tag {b}"))),
        }
    }
    #[inline]
    fn grow(&mut self, slots: &Slots) {
        if let Some(v) = self {
            v.grow(slots);
        }
    }
    #[inline]
    fn fresh(_: Option<&Self>) -> Option<Self> {
        Some(None)
    }
}

impl<T: Persist> Persist for Vec<T> {
    fn write(&self, w: &mut Writer) {
        w.len(self.len());
        for v in self {
            v.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        let n = r.len()?;
        // `len` bounds `n` by the bytes left, not by the memory `n` elements take: reserve a
        // bounded amount so a corrupt length gives `Truncated`/`Corrupt`, not a huge allocation.
        let mut v = Vec::with_capacity(n.min(1024));
        for _ in 0..n {
            v.extend(T::read_item(r)?);
        }
        Ok(v)
    }
    fn grow(&mut self, slots: &Slots) {
        for v in self {
            v.grow(slots);
        }
    }
    fn fresh(_: Option<&Self>) -> Option<Self> {
        Some(Vec::new())
    }
}

impl<T: Persist> Persist for Box<T> {
    fn write(&self, w: &mut Writer) {
        (**self).write(w);
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(Box::new(T::read(r)?))
    }
    fn grow(&mut self, slots: &Slots) {
        (**self).grow(slots);
    }
}

impl<T: Persist, const N: usize> Persist for [T; N] {
    fn write(&self, w: &mut Writer) {
        for v in self {
            v.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        let mut v = Vec::with_capacity(N);
        for _ in 0..N {
            v.push(T::read(r)?);
        }
        v.try_into().map_err(|_| LoadError::Corrupt("array length".into()))
    }
    fn grow(&mut self, slots: &Slots) {
        for v in self {
            v.grow(slots);
        }
    }
    fn fresh(like: Option<&Self>) -> Option<Self> {
        let mut v = Vec::with_capacity(N);
        for i in 0..N {
            v.push(T::fresh(like.map(|l| &l[i]))?);
        }
        v.try_into().ok()
    }
}

/// The number of entries a per-player (`I` = `PlayerId`) or per-team (`I` = `TeamId`) array has
/// with `slots`; `None` for an array by anything else.
fn slot_len<I: 'static>(slots: &Slots) -> Option<usize> {
    use std::any::TypeId;
    let i = TypeId::of::<I>();
    if i == TypeId::of::<crate::ids::PlayerId>() {
        Some(slots.players)
    } else if i == TypeId::of::<crate::ids::TeamId>() {
        Some(slots.teams)
    } else {
        None
    }
}

/// The types later formats added within the tables by `I`, by format: (format, the first one's
/// number, how many). Each position is in the table *after* the preceding insertions.
/// Older numbers move up past each group, including those within the cards (docs/CARDS.md).
pub(crate) fn types_added<I: 'static>() -> &'static [(u32, usize, usize)] {
    use std::any::TypeId;
    let i = TypeId::of::<I>();
    if i == TypeId::of::<ffh_data::UnitType>() {
        &[(110, 334, 4), (118, 343, 2), (118, 347, 3), (118, 351, 7)]
    } else if i == TypeId::of::<ffh_data::UnitClassType>() {
        &[(110, 255, 1), (118, 262, 2), (118, 265, 3)]
    } else if i == TypeId::of::<ffh_data::PromotionType>() {
        &[(109, super::ROLES_ADDED_109.0, super::ROLES_ADDED_109.1), (110, 360, 1), (111, 361, 44), (118, 406, 7), (118, 414, 2), (121, 405, 2)]
    } else if i == TypeId::of::<ffh_data::SpellType>() {
        &[(118, 326, 1)]
    } else if i == TypeId::of::<ffh_data::BuildingType>() {
        &[(118, 173, 2), (118, 176, 4), (118, 181, 1)]
    } else if i == TypeId::of::<ffh_data::BuildingClassType>() {
        &[(118, 134, 6)]
    } else if i == TypeId::of::<ffh_data::VictoryType>() {
        &[(116, 6, 1)]
    } else if i == TypeId::of::<ffh_data::TraitType>() {
        &[(120, 71, 1), (138, 72, 1), (140, 73, 1)]
    } else if i == TypeId::of::<ffh_data::ProjectType>() {
        &[(137, super::PROJECT_ADDED_137, 1)]
    } else {
        &[]
    }
}

/// The types later formats took out of the tables by `I`, one by one in order: (format, the number
/// it had just before it went). Each is later than every addition ([`types_added`]).
pub(crate) fn types_gone<I: 'static>() -> &'static [(u32, usize)] {
    use std::any::TypeId;
    let i = TypeId::of::<I>();
    if i == TypeId::of::<ffh_data::PromotionType>() {
        const GONE: [(u32, usize); 3] = super::gone_numbers(super::PROMOTIONS_GONE);
        &GONE
    } else if i == TypeId::of::<ffh_data::BuildingType>() {
        const GONE: [(u32, usize); 1] = super::gone_numbers(super::BUILDINGS_GONE);
        &GONE
    } else if i == TypeId::of::<ffh_data::BuildingClassType>() {
        const GONE: [(u32, usize); 1] = super::gone_numbers(super::BUILDING_CLASSES_GONE);
        &GONE
    } else {
        &[]
    }
}

/// The number type `now` had while the tables still held the types gone since the formats `before`
/// accepts.
fn with_the_gone<I: 'static>(now: usize, before: impl Fn(u32) -> bool) -> usize {
    types_gone::<I>().iter().rev().filter(|g| before(g.0)).fold(now, |i, &(_, at)| if i >= at { i + 1 } else { i })
}

/// The number now of the type that was number `old` before the formats `before` accepts. (A type
/// gone since reads as the one after it.)
pub(crate) fn type_index_since<I: 'static>(old: usize, before: impl Fn(u32) -> bool) -> usize {
    let i = types_added::<I>().iter().filter(|a| before(a.0)).fold(old, |i, &(_, at, n)| if i >= at { i + n } else { i });
    types_gone::<I>().iter().filter(|g| before(g.0)).fold(i, |i, &(_, at)| if i > at { i - 1 } else { i })
}

/// The number type `now` had before the formats `before` accepts.
pub(crate) fn type_index_before<I: 'static>(now: usize, before: impl Fn(u32) -> bool) -> usize {
    types_added::<I>().iter().rev().filter(|a| before(a.0)).fold(with_the_gone::<I>(now, &before), |i, &(_, at, n)| if i >= at + n { i - n } else { i })
}

/// What format 107 did to the tables by `I`.
enum TableChange {
    /// The entry at this index is gone.
    Gone(usize),
    /// One entry more at the end.
    Added,
}

fn changed_in_107<I: 'static>() -> Option<TableChange> {
    use std::any::TypeId;
    let i = TypeId::of::<I>();
    if i == TypeId::of::<ffh_data::ProjectType>() {
        Some(TableChange::Gone(super::PROJECT_GONE_107.0))
    } else if i == TypeId::of::<ffh_data::VictoryType>() {
        Some(TableChange::Added)
    } else {
        None
    }
}

/// A table as a format before 107 wrote it (a migration fixture's).
fn write_before_107<I: 'static, T: Persist>(raw: &[&T], w: &mut Writer) {
    let change = changed_in_107::<I>();
    let n = match change {
        Some(TableChange::Gone(_)) => raw.len() + 1,
        Some(TableChange::Added) => raw.len() - 1,
        None => raw.len(),
    };
    w.len(n);
    for (i, v) in raw.iter().enumerate().take(n) {
        if matches!(change, Some(TableChange::Gone(at)) if at == i) {
            T::fresh(raw.first().copied()).expect("a fresh entry").write(w);
        }
        v.write(w);
    }
}

impl<I: Idx + 'static, T: Persist> Persist for IdxVec<I, T> {
    fn write(&self, w: &mut Writer) {
        // (The migration fixtures': the types later formats added are left out.)
        let mut raw: Vec<&T> = self.raw.iter().enumerate().filter(|&(i, _)| !w.legacy_lacks::<I>(i)).map(|(_, v)| v).collect();
        let gone: Vec<(usize, T)> = types_gone::<I>()
            .iter()
            .rev()
            .filter(|g| w.before(g.0))
            .filter_map(|&(_, at)| Some((at, T::fresh(self.raw.first())?)))
            .collect();
        for (at, v) in gone.iter().filter(|g| g.0 <= self.raw.len()) {
            // (Every one gone so far came before the types the formats added.)
            raw.insert(*at, v);
        }
        if w.before(107) && !raw.is_empty() {
            return write_before_107::<I, T>(&raw, w);
        }
        w.len(raw.len());
        for v in raw {
            v.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        let mut raw = Vec::read(r)?;
        // Format 107 took a project out of its table and added a victory at the end of its own.
        if r.before(107) && !raw.is_empty() {
            match changed_in_107::<I>() {
                Some(TableChange::Gone(i)) if i < raw.len() => drop(raw.remove(i)),
                Some(TableChange::Added) => raw.extend(T::fresh(raw.last())),
                _ => {}
            }
        }
        for &(version, at, n) in types_added::<I>() {
            if r.before(version) && raw.len() >= at {
                let mut added = Vec::with_capacity(n);
                for _ in 0..n {
                    added.extend(T::fresh(raw.last()));
                }
                raw.splice(at..at, added);
            }
        }
        for &(_, at) in types_gone::<I>().iter().filter(|g| r.before(g.0)) {
            if at < raw.len() {
                raw.remove(at);
            }
        }
        Ok(IdxVec::from_vec(raw))
    }
    fn grow(&mut self, slots: &Slots) {
        for v in self.raw.iter_mut() {
            v.grow(slots);
        }
        let Some(n) = slot_len::<I>(slots) else { return };
        // An empty array is not sized yet (see `Persist::grow`).
        while !self.raw.is_empty() && self.raw.len() < n {
            let Some(mut v) = T::fresh(self.raw.first()) else {
                panic!("no fresh entry for a per-slot array of {}", std::any::type_name::<T>())
            };
            v.grow(slots);
            self.raw.push(v);
        }
    }
    fn fresh(like: Option<&Self>) -> Option<Self> {
        // Sized like its neighbour (`like`), the entries fresh; a per-slot array is then sized to
        // the new slots by the caller's `grow`.
        let mut raw = Vec::new();
        for e in like.map_or(&[][..], |l| &l.raw[..]) {
            raw.push(T::fresh(Some(e))?);
        }
        Some(IdxVec::from_vec(raw))
    }
}

impl<K: Persist + Ord, V: Persist> Persist for BTreeMap<K, V> {
    fn write(&self, w: &mut Writer) {
        w.len(self.len());
        for (k, v) in self {
            k.write(w);
            v.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        let n = r.len()?;
        let mut m = BTreeMap::new();
        for _ in 0..n {
            let k = K::read(r)?;
            let v = V::read(r)?;
            if m.insert(k, v).is_some() {
                return Err(LoadError::Corrupt("duplicate map key".into()));
            }
        }
        Ok(m)
    }
    fn grow(&mut self, slots: &Slots) {
        for v in self.values_mut() {
            v.grow(slots);
        }
    }
    fn fresh(_: Option<&Self>) -> Option<Self> {
        Some(BTreeMap::new())
    }
}

/// Nothing (the payload of a dropped kind: `persist_enum!`'s `gone`).
impl Persist for () {
    fn write(&self, _: &mut Writer) {}
    fn read(_: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(())
    }
}

impl<A: Persist, B: Persist> Persist for (A, B) {
    fn write(&self, w: &mut Writer) {
        self.0.write(w);
        self.1.write(w);
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        let a = A::read(r)?;
        let b = B::read(r)?;
        Ok((a, b))
    }
    fn grow(&mut self, slots: &Slots) {
        self.0.grow(slots);
        self.1.grow(slots);
    }
    fn fresh(like: Option<&Self>) -> Option<Self> {
        Some((A::fresh(like.map(|l| &l.0))?, B::fresh(like.map(|l| &l.1))?))
    }
}

impl<A: Persist, B: Persist, C: Persist> Persist for (A, B, C) {
    fn write(&self, w: &mut Writer) {
        self.0.write(w);
        self.1.write(w);
        self.2.write(w);
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        let a = A::read(r)?;
        let b = B::read(r)?;
        let c = C::read(r)?;
        Ok((a, b, c))
    }
    fn grow(&mut self, slots: &Slots) {
        self.0.grow(slots);
        self.1.grow(slots);
        self.2.grow(slots);
    }
    fn fresh(like: Option<&Self>) -> Option<Self> {
        Some((A::fresh(like.map(|l| &l.0))?, B::fresh(like.map(|l| &l.1))?, C::fresh(like.map(|l| &l.2))?))
    }
}

/// A slab keeps its ids: every slot ever allocated is written (removed ones as `None`), so the
/// loaded slab has the same live ids and hands out the same next id.
impl<I: Idx, T: Persist> Persist for Slab<I, T> {
    fn write(&self, w: &mut Writer) {
        let slots: Vec<Option<&T>> = self.slots().collect();
        w.len(slots.len());
        for s in slots {
            match s {
                None => w.u8(0),
                Some(v) => {
                    w.u8(1);
                    v.write(w);
                }
            }
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(Slab::from_slots(Vec::<Option<T>>::read(r)?))
    }
    fn grow(&mut self, slots: &Slots) {
        for (_, v) in self.iter_mut() {
            v.grow(slots);
        }
    }
}

// ---- interior-mutable caches (C++ `mutable` members): saved like plain values ----

impl<T: Persist + Copy> Persist for Cell<T> {
    fn write(&self, w: &mut Writer) {
        self.get().write(w);
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(Cell::new(T::read(r)?))
    }
}

impl<T: Persist> Persist for RefCell<T> {
    fn write(&self, w: &mut Writer) {
        self.borrow().write(w);
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(RefCell::new(T::read(r)?))
    }
    fn grow(&mut self, slots: &Slots) {
        self.get_mut().grow(slots);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip<T: Persist + PartialEq + std::fmt::Debug>(v: T) {
        let mut w = Writer::new();
        v.write(&mut w);
        let bytes = w.into_bytes();
        let mut r = Reader::new(&bytes);
        assert_eq!(T::read(&mut r).unwrap(), v);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn primitives_round_trip() {
        for v in [0i32, 1, -1, 63, -64, 64, i32::MAX, i32::MIN] {
            round_trip(v);
        }
        for v in [0u32, 127, 128, u32::MAX] {
            round_trip(v);
        }
        round_trip(u64::MAX);
        round_trip(i64::MIN);
        round_trip(true);
        round_trip(String::from("Kael's \u{2603}"));
        round_trip(Some(vec![(1u8, -5i32), (2, 7)]));
        round_trip([3i32, -4, 5]);
        round_trip(BTreeMap::from([(String::from("a"), 1i32), (String::from("b"), 2)]));
    }

    #[test]
    fn small_values_are_compact() {
        let mut w = Writer::new();
        0i32.write(&mut w);
        (-1i32).write(&mut w);
        63i32.write(&mut w);
        assert_eq!(w.into_bytes().len(), 3);
    }

    #[test]
    fn malformed_input_fails_cleanly() {
        assert!(matches!(i32::read(&mut Reader::new(&[0x80])), Err(LoadError::Truncated)));
        assert!(bool::read(&mut Reader::new(&[2])).is_err());
        assert!(Option::<u8>::read(&mut Reader::new(&[7])).is_err());
        // A length longer than the input.
        assert!(Vec::<u8>::read(&mut Reader::new(&[0xff, 0xff, 0x03])).is_err());
        assert!(u64::read(&mut Reader::new(&[0xff; 11])).is_err());
        assert!(u16::read(&mut Reader::new(&[0xff, 0xff, 0x7f])).is_err());
    }

    #[test]
    fn slab_keeps_ids() {
        use crate::ids::UnitId;
        let mut s: Slab<UnitId, i32> = Slab::new();
        let a = s.insert(10);
        let b = s.insert(20);
        let c = s.insert(30);
        s.remove(b);
        let mut w = Writer::new();
        s.write(&mut w);
        let bytes = w.into_bytes();
        let t = Slab::<UnitId, i32>::read(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(t.len(), 2);
        assert_eq!((t[a], t[c]), (10, 30));
        assert!(!t.contains(b));
        assert_eq!(t.next_id(), s.next_id());
    }
}
