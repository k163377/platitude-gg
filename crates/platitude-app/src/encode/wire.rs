//! How a typed Rust value reaches QML as a JS value, and comes back.
//!
//! One record is a `QVariantMap` of named fields — a JS object on the
//! other side — and a list of them is a `QVariantList`, a JS array. The
//! map is built and read in exactly one place per type (its [`Record`]
//! impl), so a field added, renamed or retyped is a compile error here
//! and a named key there.
//!
//! **The Qt value is built when it is read**, not held beside the Rust
//! value: a read is bounded by the delegates on screen, while holding it
//! stands the whole window's lanes and chips on Qt's heap, past the
//! memory budget (ci/baseline/code-costs-windows-x64.md §メモリの形).
//!
//! Three wrappers — [`Listed<T>`], [`One<T>`], [`Optional<T>`] — each a
//! model role (`QVariantConvertible`) and a `#[qslot]` argument or answer
//! (`QMetaTypeCompatible`). qtbridge implements those two for its own
//! containers only, and a property (`QPropertyMember`) comes with them
//! for any type that is also `PartialEq` — which is why [`Optional`] is
//! not.

use qtbridge::qtbridge_runtime::QMetaTypeGet;
use qtbridge::qtbridge_type_lib::{QMetaType, QString, QVariant, QVariantList, QVariantMap};
use qtbridge::{QMetaTypeCompatible, QVariantConvertible};

use super::metatype;

/// A record with a JS object's shape: named fields, each read by QML as
/// its own type.
pub trait Record: Sized {
    fn to_map(&self) -> QVariantMap;
    /// The inverse. A missing or mistyped field is `None`.
    fn from_map(map: &QVariantMap) -> Option<Self>;
}

/// What one field of a record may hold, as QML reads it.
pub(crate) trait FieldValue {
    fn variant(&self) -> QVariant;
}

/// The inverse of [`FieldValue`]: a value of another type that does not
/// convert is `None` (`QVariant::canConvert`, then the value).
pub(crate) trait FieldRead: Sized {
    fn read(variant: &QVariant) -> Option<Self>;
}

/// Every type the bridge itself carries by value, and the three wrappers.
macro_rules! field_by_bridge {
    ($([$($generic:tt)*] $ty:ty),* $(,)?) => {
        $(impl<$($generic)*> FieldValue for $ty {
            fn variant(&self) -> QVariant {
                QVariantConvertible::to_qvariant(self)
            }
        }

        impl<$($generic)*> FieldRead for $ty {
            fn read(variant: &QVariant) -> Option<Self> {
                QVariantConvertible::try_from_qvariant(variant)
            }
        })*
    };
}
// A `String` field reads through the bridge's own conversion, `String::from(&QString)`, which
// reads the UTF-16 straight (`from_utf16_lossy`, no `QByteArray` between: upstream's intended
// form); an unpaired surrogate comes out as U+FFFD (`encode::tests::wire_qml`). Not counting the UTF-8 length
// first to allocate once: quicker on a short CJK string, slower on a long one (two scans), and no
// difference told on the product's path (`GitFacts.chipsShown`, 1 to 30 chips, ASCII and CJK —
// ci/baseline/code-costs-windows-x64.md §橋の値の組み立て).
field_by_bridge!(
    [] bool,
    [] i32,
    [] u32,
    [] i64,
    [] u64,
    [] f64,
    [] String,
    [] Vec<String>,
    [] Vec<i32>,
    [T: Record] Listed<T>,
    [T: Record] One<T>,
    [T: Record] Optional<T>,
);

impl FieldValue for str {
    fn variant(&self) -> QVariant {
        QVariant::from(&QString::from(self))
    }
}

/// A record nested in a record (`encode::Marks`).
impl FieldValue for QVariantMap {
    fn variant(&self) -> QVariant {
        QVariant::from(self)
    }
}

impl FieldRead for QVariantMap {
    fn read(variant: &QVariant) -> Option<Self> {
        variant.value::<QVariantMap>()
    }
}

pub(crate) struct Fields(QVariantMap);

impl Fields {
    pub(crate) fn new() -> Self {
        Self(QVariantMap::default())
    }

    pub(crate) fn put<V: FieldValue + ?Sized>(mut self, key: &'static str, value: &V) -> Self {
        self.0.insert(key_of(key), value.variant());
        self
    }

    /// A value where there is one, the field left out where there is none
    /// ([`optional_field`] reads it back).
    pub(crate) fn put_some<V: FieldValue>(self, key: &'static str, value: Option<&V>) -> Self {
        match value {
            Some(value) => self.put(key, value),
            None => self,
        }
    }

    /// A record nested where there is one, the field left out where there
    /// is none ([`optional_record`] reads it back).
    pub(crate) fn put_record<T: Record>(self, key: &'static str, value: Option<&T>) -> Self {
        match value {
            Some(value) => self.put(key, &value.to_map()),
            None => self,
        }
    }

    pub(crate) fn done(self) -> QVariantMap {
        self.0
    }
}

/// One named field read back. An absent one is `None`.
pub(crate) fn field<T: FieldRead>(map: &QVariantMap, key: &'static str) -> Option<T> {
    T::read(&map.get(&key_of(key))?)
}

/// Whether the record has a field `key` holding something — what a field
/// that may be left out is told apart by.
pub(crate) fn has_field(map: &QVariantMap, key: &'static str) -> bool {
    map.get(&key_of(key)).is_some_and(|value| value.is_valid())
}

/// A field put by [`Fields::put_some`]: `Some(None)` where it was left
/// out, `None` where one is there and does not read — a refusal, like any
/// field.
pub(crate) fn optional_field<T: FieldRead>(
    map: &QVariantMap,
    key: &'static str,
) -> Option<Option<T>> {
    if !has_field(map, key) {
        return Some(None);
    }
    field(map, key).map(Some)
}

/// The same of a record nested by [`Fields::put_record`].
pub(crate) fn optional_record<T: Record>(
    map: &QVariantMap,
    key: &'static str,
) -> Option<Option<T>> {
    match optional_field(map, key)? {
        None => Some(None),
        Some(nested) => T::from_map(&nested).map(Some),
    }
}

/// A field's name as Qt keys it, made once per name and thread and copied
/// after (an implicitly shared `QString`: the copy is a count). Records are
/// built on every read, from the same few dozen names, and turning each to
/// UTF-16 on every build is a visible share of a row's
/// (ci/baseline/code-costs-windows-x64.md §橋の値の組み立て).
///
/// A copy, not the cache lent out to `insert_clone`: no difference told on
/// the product's path (same section), and a nested record looking its own
/// keys up while the cache is lent would hit `RefCell already borrowed`.
fn key_of(name: &'static str) -> QString {
    thread_local! {
        static KEYS: std::cell::RefCell<std::collections::HashMap<(usize, usize), QString>> =
            std::cell::RefCell::new(std::collections::HashMap::new());
    }
    // By where the literal lives and how long it is, never by hashing its
    // text: a name is one string in the image, and a name stored twice
    // merely takes two entries.
    KEYS.with_borrow_mut(|keys| {
        keys.entry((name.as_ptr().addr(), name.len()))
            .or_insert_with(|| QString::from(name))
            .clone()
    })
}

// ---------------------------------------------------------------------------

/// The C++ value a `#[qslot]` takes or answers for a wrapper, as the
/// bridge reads and writes it in the call's argument array: laid out as
/// the Qt type itself (`repr(transparent)` over cxx-qt-lib's layout of
/// it), under the metatype Qt knows that type by.
///
/// Kept though cxx-qt-lib has the same Qt types: these are the
/// `QMetaTypeCompatible` side, naming a slot's metatype to qtbridge, not a
/// stand-in for the container (`each_slot_wire_is_its_qt_type`).
macro_rules! slot_wire {
    ($(#[$doc:meta])* $name:ident($inner:ty) = $metatype:ident) => {
        $(#[$doc])*
        #[repr(transparent)]
        pub struct $name($inner);

        impl QMetaTypeGet for $name {
            fn get_qmetatype() -> QMetaType {
                metatype::$metatype()
            }
        }
    };
}

slot_wire!(
    /// [`Listed`] in a slot: a `QVariantList`.
    ListWire(QVariantList) = variant_list
);
slot_wire!(
    /// [`One`] in a slot: a `QVariantMap`.
    MapWire(QVariantMap) = variant_map
);
slot_wire!(
    /// [`Optional`] in a slot: a `QVariant`, invalid for nothing.
    VariantWire(QVariant) = variant
);

// ---------------------------------------------------------------------------

/// A list of records: a JS array of objects on the other side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed<T> {
    items: Vec<T>,
}

impl<T> Default for Listed<T> {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}

impl<T> Listed<T> {
    pub fn new(items: Vec<T>) -> Self {
        Self { items }
    }
}

impl<T: Record> Listed<T> {
    /// Built for this read (see the module).
    fn to_list(&self) -> QVariantList {
        let mut list = QVariantList::default();
        list.reserve(isize::try_from(self.items.len()).unwrap_or(isize::MAX));
        for record in &self.items {
            list.append(QVariant::from(&record.to_map()));
        }
        list
    }

    /// A missing or mistyped field in any element is `None`.
    fn read(list: &QVariantList) -> Option<Vec<T>> {
        let mut out = Vec::with_capacity(usize::try_from(list.len()).unwrap_or(0));
        for element in list {
            out.push(T::from_map(&element.value::<QVariantMap>()?)?);
        }
        Some(out)
    }
}

impl<T> std::ops::Deref for Listed<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.items
    }
}

impl<T: Record> QVariantConvertible for Listed<T> {
    fn to_qvariant(&self) -> QVariant {
        QVariant::from(&self.to_list())
    }

    fn try_from_qvariant(value: &QVariant) -> Option<Self> {
        Self::read(&value.value::<QVariantList>()?).map(Self::new)
    }
}

impl<T: Record> QMetaTypeCompatible for Listed<T> {
    type CompatibleType = ListWire;

    fn to_compatible(&self) -> ListWire {
        ListWire(self.to_list())
    }

    /// An element that does not read is no shape this side hands out: it
    /// is logged and left out rather than taking the call down.
    #[expect(
        unsafe_code,
        reason = "qtbridge's trait marks it unsafe for a QObject pointer, which a record never holds"
    )]
    unsafe fn from_compatible(wire: &ListWire) -> Self {
        let mut out = Vec::with_capacity(usize::try_from(wire.0.len()).unwrap_or(0));
        for (i, element) in wire.0.iter().enumerate() {
            match element
                .value::<QVariantMap>()
                .and_then(|map| T::from_map(&map))
            {
                Some(record) => out.push(record),
                None => tracing::warn!(
                    index = i,
                    record = std::any::type_name::<T>(),
                    "a record handed back from QML did not read"
                ),
            }
        }
        Self::new(out)
    }
}

impl<T: platitude_core::mem::Footprint> platitude_core::mem::Footprint for Listed<T> {
    fn heap_bytes(&self) -> usize {
        self.items.heap_bytes()
    }
}

// ---------------------------------------------------------------------------

/// One record, always there: a JS object on the other side.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct One<T> {
    value: T,
}

impl<T> One<T> {
    pub fn new(value: T) -> Self {
        Self { value }
    }
}

impl<T> std::ops::Deref for One<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T: Record> QVariantConvertible for One<T> {
    fn to_qvariant(&self) -> QVariant {
        QVariant::from(&self.value.to_map())
    }

    fn try_from_qvariant(value: &QVariant) -> Option<Self> {
        T::from_map(&value.value::<QVariantMap>()?).map(Self::new)
    }
}

impl<T: Record + Default> QMetaTypeCompatible for One<T> {
    type CompatibleType = MapWire;

    fn to_compatible(&self) -> MapWire {
        MapWire(self.value.to_map())
    }

    /// A record that does not read is logged and answered as the default
    /// (as for [`Listed`]).
    #[expect(unsafe_code, reason = "as for `Listed`")]
    unsafe fn from_compatible(wire: &MapWire) -> Self {
        T::from_map(&wire.0).map_or_else(
            || {
                tracing::warn!(
                    record = std::any::type_name::<T>(),
                    "a record handed back from QML did not read"
                );
                Self::default()
            },
            Self::new,
        )
    }
}

impl<T: platitude_core::mem::Footprint> platitude_core::mem::Footprint for One<T> {
    fn heap_bytes(&self) -> usize {
        self.value.heap_bytes()
    }
}

// ---------------------------------------------------------------------------

/// One record or nothing: the JS object, or `undefined` (an invalid
/// `QVariant`). The reader tests it for truth and nothing else.
///
/// Or one number or nothing (`Optional<i32>`): a number that may be
/// missing and is no index — a count (`DiffModel.gapHidden()`,
/// `CommandsModel.letRecordsThrough()`). One inside a record is a field
/// left out instead (`Fields::put_some`). A row, a line's number and a
/// lane keep Qt's -1 (rules-refs app-ui). Its reader asks
/// `=== undefined`, since 0 is a number and falsy.
///
/// **A role, or a slot's argument or answer — never a property**: a
/// property read converts to its declared metatype
/// (`handleMetaCallReadProperty`), and an invalid value ends the process
/// with "Property type mismatch". The
/// bridge makes a property of any `PartialEq` type that crosses by value,
/// so this one is not `PartialEq` — compare what it holds (`*a == *b`).
/// A property that may hold nothing is a revision property beside a slot
/// answering this (`RepoTab.remoteBranchRevision` / `remoteBranchAsked()`).
#[derive(Debug, Clone)]
pub struct Optional<T> {
    value: Option<T>,
}

impl<T> Optional<T> {
    pub fn new(value: Option<T>) -> Self {
        Self { value }
    }

    pub fn some(value: T) -> Self {
        Self::new(Some(value))
    }

    pub fn none() -> Self {
        Self::new(None)
    }
}

impl<T> std::ops::Deref for Optional<T> {
    type Target = Option<T>;

    fn deref(&self) -> &Option<T> {
        &self.value
    }
}

impl<T> Default for Optional<T> {
    fn default() -> Self {
        Self::none()
    }
}

impl<T: Record> QVariantConvertible for Optional<T> {
    fn to_qvariant(&self) -> QVariant {
        self.value
            .as_ref()
            .map_or_else(QVariant::default, |v| QVariant::from(&v.to_map()))
    }

    /// An invalid value is "nothing", not a refusal.
    fn try_from_qvariant(value: &QVariant) -> Option<Self> {
        if !value.is_valid() {
            return Some(Self::none());
        }
        T::from_map(&value.value::<QVariantMap>()?).map(Self::some)
    }
}

impl<T: Record> QMetaTypeCompatible for Optional<T> {
    type CompatibleType = VariantWire;

    fn to_compatible(&self) -> VariantWire {
        VariantWire(QVariantConvertible::to_qvariant(self))
    }

    #[expect(unsafe_code, reason = "as for `Listed`")]
    unsafe fn from_compatible(wire: &VariantWire) -> Self {
        QVariantConvertible::try_from_qvariant(&wire.0).unwrap_or_else(|| {
            tracing::warn!(
                record = std::any::type_name::<T>(),
                "a record handed back from QML did not read"
            );
            Self::none()
        })
    }
}

impl QVariantConvertible for Optional<i32> {
    fn to_qvariant(&self) -> QVariant {
        self.value
            .as_ref()
            .map_or_else(QVariant::default, QVariantConvertible::to_qvariant)
    }

    /// An invalid value is "nothing", not a refusal.
    fn try_from_qvariant(value: &QVariant) -> Option<Self> {
        if !value.is_valid() {
            return Some(Self::none());
        }
        i32::try_from_qvariant(value).map(Self::some)
    }
}

impl QMetaTypeCompatible for Optional<i32> {
    type CompatibleType = VariantWire;

    fn to_compatible(&self) -> VariantWire {
        VariantWire(QVariantConvertible::to_qvariant(self))
    }

    #[expect(unsafe_code, reason = "as for `Listed`")]
    unsafe fn from_compatible(wire: &VariantWire) -> Self {
        QVariantConvertible::try_from_qvariant(&wire.0).unwrap_or_else(|| {
            tracing::warn!("a number handed back from QML did not read");
            Self::none()
        })
    }
}

impl<T: platitude_core::mem::Footprint> platitude_core::mem::Footprint for Optional<T> {
    fn heap_bytes(&self) -> usize {
        self.value.heap_bytes()
    }
}

// ---------------------------------------------------------------------------

/// Qt's word for no text — an empty string — read as none, and any other
/// text as itself, a blank too: for a `#[qslot]`'s text argument its QML
/// callers leave empty for none (a start point, the remote to fetch, a
/// rebase's `onto`, a renamed file's old path, the branch a pull
/// fast-forwards), and a record's text field read back the same way
/// (`HeadPush`'s upstream, its marks and the keys of what the branch
/// tracks).
pub(crate) fn optional_text<S: AsRef<str>>(text: S) -> Option<S> {
    Some(text).filter(|text| !text.as_ref().is_empty())
}

/// An object name a `#[qslot]` is handed back: the hex a model spelled
/// it in (`Oid::to_hex`), read once here. `Ok(None)` for an empty one — a
/// row with no object, a lease left to git — and `Err` for text that names
/// no object — a blank included, and anything git would read as a
/// revision —, which the caller turns away rather than pass on: git reads
/// a lease's second half as a revision, so a ref's name there would pin
/// to wherever that ref stands as the push runs.
pub(crate) fn pinned_oid(
    hex: &str,
) -> Result<Option<platitude_core::Oid>, platitude_core::oid::OidParseError> {
    optional_text(hex)
        .map(platitude_core::Oid::from_hex_str)
        .transpose()
}

/// The other way across: an object name as a model spells it for QML
/// (`Oid::to_hex`), and Qt's word for none — an empty string — where there
/// is none, the one place it is.
pub(crate) fn oid_text<O: std::borrow::Borrow<platitude_core::Oid>>(oid: Option<O>) -> String {
    oid.map_or_else(String::new, |oid| oid.borrow().to_hex())
}

/// [`pinned_oid`] where an empty name and a malformed one alike are no
/// object: the slot answers as for a row that has none.
pub(crate) fn oid_arg(hex: &str) -> Option<platitude_core::Oid> {
    pinned_oid(hex).ok().flatten()
}

/// A word or an object name a `#[qslot]` was handed that names nothing on
/// this side — a caller's bug, and the slot does nothing with it: said in
/// the words a record that does not read is, since the press leaves a run
/// no other trace of it (`cargo xtask verify-ui`'s `verify::misreads`).
/// `what` is what it was to name (`a reset mode`).
pub(crate) fn unread_word(what: &str, word: &str) {
    tracing::warn!(word, "{what} handed back from QML did not read");
}

/// [`oid_arg`] for a slot that acts on the object, where a name that is
/// none is said ([`unread_word`]) and the slot does nothing.
pub(crate) fn acted_oid(what: &str, hex: &str) -> Option<platitude_core::Oid> {
    let oid = oid_arg(hex);
    if oid.is_none() {
        unread_word(what, hex);
    }
    oid
}

/// The branch tip and the commit a `Move <branch> to <remote branch>?` question showed
/// (`moveAskTip` / `moveAskOnto`), as answered; none where either is no
/// object — before any question.
pub(crate) fn move_seen(tip: &str, onto: &str) -> Option<platitude_core::session::MoveSeen> {
    oid_arg(tip)
        .zip(oid_arg(onto))
        .map(|(tip, onto)| platitude_core::session::MoveSeen { tip, onto })
}

/// A running number (a write's id — one count for the whole process,
/// `platitude_core::OperationId` —, a session's HEAD report's) as the
/// bridge carries it. Both count from one and never reach `i32::MAX`, so
/// the saturation is a formality.
pub(crate) fn bridge_id(number: u64) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    struct Probe {
        word: String,
        count: i32,
        on: bool,
    }

    impl Record for Probe {
        fn to_map(&self) -> QVariantMap {
            Fields::new()
                .put("word", &self.word)
                .put("count", &self.count)
                .put("on", &self.on)
                .done()
        }

        fn from_map(map: &QVariantMap) -> Option<Self> {
            Some(Self {
                word: field(map, "word")?,
                count: field(map, "count")?,
                on: field(map, "on")?,
            })
        }
    }

    fn probes() -> Vec<Probe> {
        vec![
            Probe {
                word: "main".into(),
                count: 3,
                on: true,
            },
            Probe {
                word: String::new(),
                count: -1,
                on: false,
            },
        ]
    }

    /// The two conversions the bridge runs for a slot's argument, back to
    /// back in Rust — no meta-call and no QML engine. What QML hands a
    /// slot, and makes of its answer, is `encode::tests::wire_qml`'s.
    fn through_a_slot<W: QMetaTypeCompatible>(value: &W) -> W {
        from_a_slot(&value.to_compatible())
    }

    /// The bridge's read of a slot's argument.
    #[expect(
        unsafe_code,
        reason = "the trait's method is unsafe for QObject pointers"
    )]
    fn from_a_slot<W: QMetaTypeCompatible>(wire: &W::CompatibleType) -> W {
        // SAFETY: the wires under test carry records, which hold no QObject.
        unsafe { W::from_compatible(wire) }
    }

    /// By the same conversions the bridge runs for a role, a property and a
    /// slot, called from Rust.
    #[test]
    fn a_list_of_records_round_trips_through_qt_containers() {
        let listed = Listed::new(probes());
        let variant = listed.to_qvariant();
        assert_eq!(
            Listed::<Probe>::try_from_qvariant(&variant),
            Some(listed.clone())
        );
        assert_eq!(through_a_slot(&listed), listed);
        assert_eq!(
            Listed::<Probe>::try_from_qvariant(&Listed::<Probe>::default().to_qvariant()),
            Some(Listed::default())
        );
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].word, "main");
    }

    /// A copy of a `QList<QVariant>` is the list's own copy constructor —
    /// not brace-initialisation, which GCC resolves to the
    /// `initializer_list` one: a one-element list holding the original.
    /// Run under GCC too (`cargo xtask linux test -p platitude-app`).
    #[test]
    fn a_copied_list_of_records_keeps_every_element() {
        let list = Listed::new(probes()).to_list();
        let copied = list.clone();
        assert_eq!(copied.len(), 2);
        let first = copied
            .get(0)
            .and_then(|element| element.value::<QVariantMap>())
            .map(|map| Probe::from_map(&map));
        assert_eq!(first, Some(Some(probes().remove(0))));
        assert_eq!(Listed::<Probe>::read(&copied), Some(probes()));
    }

    #[test]
    fn one_record_and_an_optional_one_round_trip() {
        let one = One::new(probes().remove(0));
        assert_eq!(
            One::<Probe>::try_from_qvariant(&one.to_qvariant()),
            Some(one.clone())
        );
        assert_eq!(through_a_slot(&one), one);
        assert_eq!(one.word, "main");

        let some = Optional::some(probes().remove(1));
        let back = Optional::<Probe>::try_from_qvariant(&some.to_qvariant()).map(|o| o.value);
        assert_eq!(back, Some(Some(probes().remove(1))));
        assert_eq!(*through_a_slot(&some), *some);
        assert!(some.is_some());
        let none = Optional::<Probe>::none();
        assert!(!none.to_qvariant().is_valid());
        let back = Optional::<Probe>::try_from_qvariant(&none.to_qvariant()).map(|o| o.value);
        assert_eq!(back, Some(None));
        assert_eq!(
            *from_a_slot::<Optional<Probe>>(&VariantWire(QVariant::default())),
            None
        );
    }

    /// Nought is a number, not the nothing beside it.
    #[test]
    fn an_optional_number_round_trips_with_nought_apart_from_none() {
        for value in [Some(0), Some(7), Some(-3), None] {
            let wired = Optional::new(value);
            assert_eq!(wired.to_qvariant().is_valid(), value.is_some());
            let back = Optional::<i32>::try_from_qvariant(&wired.to_qvariant()).map(|o| o.value);
            assert_eq!(back, Some(value));
            assert_eq!(*through_a_slot(&wired), value);
        }
    }

    #[test]
    fn a_missing_field_is_a_refusal_and_not_a_default() {
        let short = Fields::new().put("word", "x").done();
        assert_eq!(Probe::from_map(&short), None);
        let mut list = QVariantList::default();
        list.append(QVariant::from(&short));
        assert_eq!(Listed::<Probe>::read(&list), None);
        // The slot road leaves such an element out instead.
        assert_eq!(from_a_slot::<Listed<Probe>>(&ListWire(list)).len(), 0);
        assert_eq!(
            from_a_slot::<One<Probe>>(&MapWire(short.clone())),
            One::default()
        );
        assert_eq!(
            *from_a_slot::<Optional<Probe>>(&VariantWire(QVariant::from(&short))),
            None
        );
    }

    /// A property can be any type the bridge carries by value that is also
    /// `PartialEq` (qtbridge's blanket `QPropertyMember`); `Optional` must
    /// stay out, since an invalid value read as a property ends the
    /// process. A `PartialEq` added to it stops the test build.
    #[test]
    fn of_the_three_only_optional_is_no_property() {
        struct Is<T>(std::marker::PhantomData<T>);
        trait NoProperty {
            const PROPERTY: bool = false;
        }
        impl<T> NoProperty for Is<T> {}
        impl<T: qtbridge::QPropertyMember> Is<T> {
            const PROPERTY: bool = true;
        }
        const {
            assert!(Is::<Listed<Probe>>::PROPERTY);
            assert!(Is::<One<Probe>>::PROPERTY);
            assert!(!Is::<Optional<Probe>>::PROPERTY);
            assert!(!Is::<Optional<i32>>::PROPERTY);
        }
    }

    /// Records inside a record: built and read back while the outer one is
    /// mid-way through its own fields, each looking its own keys up
    /// ([`key_of`] holds its cache only for the lookup).
    #[derive(Debug, Clone, PartialEq, Default)]
    struct Nest {
        name: String,
        inner: Listed<Probe>,
        one: One<Probe>,
    }

    impl Record for Nest {
        fn to_map(&self) -> QVariantMap {
            Fields::new()
                .put("name", &self.name)
                .put("inner", &self.inner)
                .put("one", &self.one)
                .done()
        }

        fn from_map(map: &QVariantMap) -> Option<Self> {
            Some(Self {
                name: field(map, "name")?,
                inner: field(map, "inner")?,
                one: field(map, "one")?,
            })
        }
    }

    #[test]
    fn a_record_inside_a_record_builds_and_reads_back() {
        let nest = Nest {
            name: "outer".into(),
            inner: Listed::new(probes()),
            one: One::new(probes().remove(0)),
        };
        assert_eq!(Nest::from_map(&nest.to_map()), Some(nest.clone()));
        let nested = Listed::new(vec![nest.clone(), Nest::default()]);
        assert_eq!(through_a_slot(&nested), nested);
    }

    /// The slot wires are read and written in place of the Qt value, so
    /// each must be exactly its size and carry the metatype Qt gives it.
    #[test]
    fn each_slot_wire_is_its_qt_type() {
        use std::mem::size_of;
        assert_eq!(size_of::<ListWire>(), size_of::<QVariantList>());
        assert_eq!(size_of::<MapWire>(), size_of::<QVariantMap>());
        assert_eq!(size_of::<VariantWire>(), size_of::<QVariant>());
        assert_eq!(ListWire::get_qmetatype().name(), "QVariantList");
        assert_eq!(MapWire::get_qmetatype().name(), "QVariantMap");
        assert_eq!(VariantWire::get_qmetatype().name(), "QVariant");
    }

    /// Only empty is none: a blank is text, for whoever reads it to judge.
    #[test]
    fn empty_text_is_none_and_any_other_is_itself() {
        assert_eq!(optional_text(String::new()), None);
        assert_eq!(optional_text(""), None);
        assert_eq!(optional_text(" "), Some(" "));
        assert_eq!(
            optional_text(String::from("origin")),
            Some("origin".to_string())
        );
    }

    /// An object name comes back as the model spelled it; empty is no
    /// object, and a blank or a name git would read as a revision (a
    /// branch, an abbreviation) is none either.
    #[test]
    fn an_object_name_is_read_whole_or_not_at_all() {
        let hex = "0123456789abcdef0123456789abcdef01234567";
        let oid = platitude_core::Oid::from_hex_str(hex).expect("an id");
        assert_eq!(pinned_oid(hex), Ok(Some(oid)));
        assert!(pinned_oid(&format!(" {hex}")).is_err());
        assert!(pinned_oid(" ").is_err());
        assert_eq!(pinned_oid(""), Ok(None));
        let sha256 = "0".repeat(63) + "1";
        let pin = pinned_oid(&sha256).expect("an object name");
        assert_eq!(pin.map(|oid| oid.to_hex()), Some(sha256));
        for revision in ["main", "HEAD", "origin/main", &hex[..39], &hex[..12]] {
            assert!(pinned_oid(revision).is_err(), "{revision:?}");
        }
        assert_eq!(oid_arg(hex), Some(oid));
        assert_eq!(oid_arg(""), None);
        assert_eq!(oid_text(Some(oid)), hex);
        assert_eq!(oid_text(Some(&oid)), hex);
        assert_eq!(oid_text(None::<platitude_core::Oid>), "");
        assert_eq!(oid_arg("main"), None);
    }
}
