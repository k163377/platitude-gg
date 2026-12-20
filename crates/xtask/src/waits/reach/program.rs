//! The harness read as one program: each name resolved to what it stands
//! for, each call to what it calls (`super::calls`), and each stretch of
//! code to what it does ([`Effect`], `super::effects`) — a function's
//! effects being its caller's, the harness's and the product's alike, a
//! function of the machinery's answering by the reach it declares
//! (`// reach(…)`), and the product's Rust and the language's own by their
//! tables (`super::product`, `super::builtins`). What differs between the
//! two sides is whose a value is: a change to the product's is an input, a
//! change to the harness's its state, wherever the code that makes it
//! stands. Here: the types the program is read into, the readings run until
//! one learns nothing new ([`Program::again`]), and the names.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use super::builtins::Made;
use super::members::Holder;
use super::origin::{Origin, Site};
use super::product::{self, Product};
use super::scan::{Facts, Head, Path, WriteKind};
use super::{Context, Declared};
use crate::lex::is_name;
use crate::qml::{Doc, UnitKind, is_type};

/// What a name stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Value {
    /// An object of a QML file read — the harness's or the product's: its
    /// file and its index there.
    Object(usize, usize),
    /// A property of such an object whose value is no such object.
    Prop(usize, usize, String),
    /// A harness or product function: file and unit.
    Function(usize, usize),
    /// Something of the product's, with its type where it is known.
    Product(Option<String>),
    /// A global object of the language's or Qt's (`Math`, `Qt`).
    Global(String),
    /// A value of the stretch's own.
    Local,
    /// A local or parameter of a stretch this one was carved out of,
    /// with the object it stands for where it is one.
    Captured(String, Option<Box<Value>>),
    Unknown,
}

/// What a stretch of code does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Effect {
    /// A harness object's property given a value; `config` where the code
    /// starts that object's operation after it (a start condition).
    Write {
        target: (usize, usize, String),
        step: bool,
        config: bool,
    },
    /// A local of the stretch it was carved from, or a container that
    /// stretch made, written from inside.
    Smuggle(String),
    /// The product written or pressed.
    Input(String),
    /// A value of the stretch it was carved from, read inside.
    Captured(String),
    /// A function's code — the harness's or the product's — whose effects
    /// are the caller's; several where a call by name may reach any of them.
    Calls(Vec<usize>),
    /// A function of the machinery's, by the reach it declares.
    Declared(String, Vec<Context>),
    /// An operation started, stopped or restarted.
    Start,
    /// A call or a write this check cannot follow.
    Unread(String),
}

/// A stretch of code: a function's or handler's body, or an argument
/// carved out of one for a context of its own.
pub(super) struct Code {
    pub doc: usize,
    pub unit: usize,
    pub range: Range<usize>,
    pub parent: Option<usize>,
    /// What it does, each with its line; filled by [`Program::read`].
    pub effects: Vec<(Effect, usize)>,
    /// The paths it holds against a count, resolved.
    pub compares: Vec<(Value, String, usize)>,
}

/// A stretch read in a context of its own.
pub(super) struct Root {
    pub code: usize,
    pub context: Context,
}

pub(super) struct Program {
    pub docs: Vec<Doc>,
    /// `docs[..harness]` are the harness's; the rest the product's.
    pub harness: usize,
    pub machinery: Vec<&'static str>,
    pub codes: Vec<Code>,
    pub roots: Vec<Root>,
    /// The top code of each unit, by `(doc, unit)`.
    top: HashMap<(usize, usize), usize>,
    facts: HashMap<(usize, usize), Facts>,
    pub(super) types: HashMap<String, usize>,
    pub(super) product: Product,
    pub declared: HashMap<(usize, usize), Declared>,
    /// Markers that are not where a declaration may stand, or that do not read.
    pub misdeclared: Vec<(usize, usize)>,
    prop_values: std::cell::RefCell<PropValues>,
    /// What each caller hands a harness function's parameter, by `(doc,
    /// unit, index)`: the one object every call names, or `None` where calls
    /// differ — found by one reading, read by the next ([`Program::again`]).
    bindings: HashMap<(usize, usize, usize), Option<Value>>,
    /// The same, as the reading under way finds it.
    collected: HashMap<(usize, usize, usize), Option<Value>>,
    /// Where what each caller hands a harness function's parameter came
    /// from, joined over the callers — read and used as `bindings` are.
    pub(super) origin_bindings: HashMap<(usize, usize, usize), Origin>,
    pub(super) origin_collected: HashMap<(usize, usize, usize), Origin>,
    /// Each local's and each function's return's origin, once read in this
    /// reading (`super::origin`).
    pub(super) local_origins: HashMap<(usize, usize), Origin>,
    pub(super) return_origins: HashMap<(usize, usize), Origin>,
    /// How many times a reading met the placeholder a local or a function's
    /// return leaves in its cache while its own origin is being read
    /// (`super::origin`). An origin computed while the count moved was joined
    /// over an answer not there yet, and is not cached: the next ask reads it
    /// whole.
    pub(super) provisional_reads: usize,
    pub(super) prop_origins: HashMap<(usize, usize, String), Origin>,
    /// What each container holds, by the site that made it, as the reading
    /// before found every put — read by this reading (`super::origin`).
    pub(super) contents: HashMap<Site, Origin>,
    /// The same, joined with what the reading under way puts.
    pub(super) contents_collected: HashMap<Site, Origin>,
    /// The members each value is given of its own, by name, as the reading
    /// before found them — read by this reading (`super::members`).
    pub(super) members: HashMap<Holder, BTreeSet<String>>,
    /// The same, with what the reading under way gives added.
    pub(super) members_collected: HashMap<Holder, BTreeSet<String>>,
    /// The harness properties whose values are being proven the language's
    /// (`super::members`), and each answer reached with none pending, by
    /// the member asked of it — for this reading.
    pub(super) proving: Vec<(usize, usize, String)>,
    pub(super) language_props: HashMap<(usize, usize, String, String), bool>,
    /// What each container is, by the site that made it, as the contract
    /// that made it says (`super::members`).
    pub(super) kinds: HashMap<Site, Made>,
}

/// The object each property holds, by `(doc, object, name)`, once read;
/// `None` for one that holds none.
type PropValues = HashMap<(usize, usize, String), Option<(usize, usize)>>;

/// The operation's type, whose functions are the operations' API.
pub(super) const OPERATION: &str = "StageTimer";

impl Program {
    pub fn new(
        docs: Vec<Doc>,
        harness: usize,
        slots: Vec<(String, String, bool)>,
        machinery: Vec<&'static str>,
    ) -> Program {
        let mut types = HashMap::new();
        for (d, doc) in docs.iter().enumerate() {
            types.entry(doc.name.clone()).or_insert(d);
        }
        let product = Product::new(&docs, harness, slots);
        let mut program = Program {
            docs,
            harness,
            machinery,
            codes: Vec::new(),
            roots: Vec::new(),
            top: HashMap::new(),
            facts: HashMap::new(),
            types,
            product,
            declared: HashMap::new(),
            misdeclared: Vec::new(),
            prop_values: std::cell::RefCell::new(HashMap::new()),
            bindings: HashMap::new(),
            collected: HashMap::new(),
            origin_bindings: HashMap::new(),
            origin_collected: HashMap::new(),
            local_origins: HashMap::new(),
            return_origins: HashMap::new(),
            provisional_reads: 0,
            prop_origins: HashMap::new(),
            contents: HashMap::new(),
            contents_collected: HashMap::new(),
            members: HashMap::new(),
            members_collected: HashMap::new(),
            proving: Vec::new(),
            language_props: HashMap::new(),
            kinds: HashMap::new(),
        };
        program.declarations();
        program
    }

    pub fn is_machinery(&self, d: usize) -> bool {
        let name = format!("{}.qml", self.docs[d].name);
        self.machinery.iter().any(|m| *m == name)
    }

    /// Reads each function's `// reach(…)` marker.
    fn declarations(&mut self) {
        for d in 0..self.harness {
            for u in 0..self.docs[d].units.len() {
                let unit = &self.docs[d].units[u];
                let Some(marker) = marker_above(&self.docs[d].lines, unit.line) else {
                    continue;
                };
                match (unit.kind, Declared::read(&marker)) {
                    (UnitKind::Function, Some(declared)) if self.is_machinery(d) => {
                        self.declared.insert((d, u), declared);
                    }
                    _ => self.misdeclared.push((d, unit.line)),
                }
            }
        }
    }

    pub(super) fn facts_of(&mut self, d: usize, u: usize) -> &Facts {
        if !self.facts.contains_key(&(d, u)) {
            let doc = &self.docs[d];
            let mut facts = super::scan::facts(&doc.tokens, doc.units[u].body.clone());
            // What its parameter list evaluates as it binds is the unit's code too.
            for range in &doc.units[u].evaluated {
                facts.absorb_beside(
                    super::scan::facts(&doc.tokens, range.clone()),
                    range.clone(),
                );
            }
            self.facts.insert((d, u), facts);
        }
        &self.facts[&(d, u)]
    }

    /// The top code of a unit, read once.
    pub fn code_of(&mut self, d: usize, u: usize) -> usize {
        if let Some(code) = self.top.get(&(d, u)) {
            return *code;
        }
        let range = self.docs[d].units[u].body.clone();
        let code = self.new_code(d, u, range, None);
        self.top.insert((d, u), code);
        self.read(code);
        code
    }

    /// Clears the reading for the next, which starts from nothing but what
    /// this one learned — what each call hands its parameters, what each
    /// container was put and given (`bindings`, `contents`, `members`): a
    /// code read before all its callers were seen is read with all of them
    /// next. Run until a reading learns nothing new, or the rule gives up
    /// (`rules`).
    pub fn again(&mut self) {
        self.bindings = std::mem::take(&mut self.collected);
        self.origin_bindings = std::mem::take(&mut self.origin_collected);
        self.contents = std::mem::take(&mut self.contents_collected);
        self.members = std::mem::take(&mut self.members_collected);
        // Every pass adds possible puts and member assignments; a later
        // inability to resolve a call must not erase what was already seen.
        self.contents_collected.clone_from(&self.contents);
        self.members_collected.clone_from(&self.members);
        self.language_props.clear();
        self.local_origins.clear();
        self.return_origins.clear();
        self.provisional_reads = 0;
        self.prop_origins.clear();
        self.codes.clear();
        self.roots.clear();
        self.top.clear();
    }

    /// Whether the reading just made bound a parameter, put something inside
    /// a container or gave a value a member, otherwise than the one before
    /// it: then it is read again.
    pub fn learned(&self) -> bool {
        self.collected != self.bindings
            || self.origin_collected != self.origin_bindings
            || self.contents_collected != self.contents
            || self.members_collected != self.members
    }

    /// What an argument's tokens stand for in `code`, where they are one
    /// path to an object.
    pub(super) fn arg_value(
        &mut self,
        code: usize,
        d: usize,
        range: Range<usize>,
    ) -> Option<Value> {
        let path = super::scan::one_path(&self.docs[d].tokens, range)?;
        match self.resolve(code, &path) {
            Value::Captured(_, Some(alias)) => Some(*alias),
            value => Some(self.objectified(value)).filter(object_value),
        }
    }

    /// A harness property that holds an object of the product's, as that
    /// object.
    fn objectified(&self, value: Value) -> Value {
        match value {
            Value::Prop(d, o, p) => match self.prop_type(d, o, &p) {
                Some(ty) => Value::Product(Some(ty)),
                None => Value::Prop(d, o, p),
            },
            other => other,
        }
    }

    /// Records what a call hands parameter `i` of `(d, u)`.
    pub(super) fn bind(&mut self, d: usize, u: usize, i: usize, value: Option<Value>) {
        match self.collected.get(&(d, u, i)) {
            None => {
                self.collected.insert((d, u, i), value);
            }
            Some(known) if *known != value => {
                self.collected.insert((d, u, i), None);
            }
            Some(_) => {}
        }
    }

    pub(super) fn new_code(
        &mut self,
        d: usize,
        u: usize,
        range: Range<usize>,
        parent: Option<usize>,
    ) -> usize {
        self.codes.push(Code {
            doc: d,
            unit: u,
            range,
            parent,
            effects: Vec::new(),
            compares: Vec::new(),
        });
        self.codes.len() - 1
    }

    // ---- Names ----

    /// Whether object `o` of file `d` is an operation: its type, or a type
    /// its type is built on, is the operation's.
    pub fn is_operation(&self, d: usize, o: usize) -> bool {
        let mut ty = self.docs[d].objects[o].ty.clone();
        for _ in 0..8 {
            if ty == OPERATION {
                return true;
            }
            let Some(&t) = self.types.get(&ty) else {
                return false;
            };
            if t >= self.harness {
                return false;
            }
            ty = self.docs[t]
                .objects
                .first()
                .map(|o| o.ty.clone())
                .unwrap_or_default();
        }
        false
    }

    /// The harness file a type is, if it is one.
    pub(super) fn harness_type(&self, ty: &str) -> Option<usize> {
        self.types.get(ty).copied().filter(|t| *t < self.harness)
    }

    /// `name` on the object: a property, a function, or one of its type's.
    pub(super) fn member(&self, d: usize, o: usize, name: &str) -> Option<Value> {
        let object = &self.docs[d].objects[o];
        if object.props.iter().any(|p| p.name == name) {
            return Some(match self.prop_value(d, o, name) {
                Some((pd, po)) => Value::Object(pd, po),
                None => Value::Prop(d, o, name.to_string()),
            });
        }
        if let Some(u) = self.docs[d].units.iter().position(|unit| {
            unit.object == o && unit.kind == UnitKind::Function && unit.name == name
        }) {
            return Some(Value::Function(d, u));
        }
        let t = *self.types.get(&object.ty)?;
        if t == d {
            return None;
        }
        // The instance binds what its type declares (`driver: driver`).
        if object.bindings.iter().any(|(b, _)| b == name)
            && self.docs[t].objects[0].props.iter().any(|p| p.name == name)
        {
            return Some(match self.bound(d, o, name) {
                Some((bd, bo)) => Value::Object(bd, bo),
                None => Value::Prop(t, 0, name.to_string()),
            });
        }
        self.member(t, 0, name)
    }

    /// The object a binding on `(d, o)` names, if it names one.
    fn bound(&self, d: usize, o: usize, name: &str) -> Option<(usize, usize)> {
        let (_, range) = self.docs[d].objects[o]
            .bindings
            .iter()
            .find(|(b, _)| b == name)?;
        self.path_object(d, o, range.clone())
    }

    /// The product type a property holds, where it is known: its declared
    /// type, or its value's.
    pub(super) fn prop_type(&self, d: usize, o: usize, name: &str) -> Option<String> {
        let prop = self.docs[d].objects[o]
            .props
            .iter()
            .find(|p| p.name == name)?;
        // A value type (`int`, `string`) is named too: what holds one holds a value, not an object.
        if !matches!(prop.ty.as_str(), "var" | "alias" | "variant" | "QtObject")
            && self.harness_type(&prop.ty).is_none()
        {
            return Some(prop.ty.clone());
        }
        match self.path_value(d, o, prop.value.clone()?)? {
            Value::Product(ty) => ty,
            Value::Prop(pd, po, p) if (pd, po, p.as_str()) != (d, o, name) => {
                self.prop_type(pd, po, &p)
            }
            _ => None,
        }
    }

    /// The object a property holds, if it holds one: its value's path, its
    /// type, or the value every instance binds it to.
    fn prop_value(&self, d: usize, o: usize, name: &str) -> Option<(usize, usize)> {
        let key = (d, o, name.to_string());
        if let Some(known) = self.prop_values.borrow().get(&key) {
            return *known;
        }
        self.prop_values.borrow_mut().insert(key.clone(), None);
        let found = self.prop_value_read(d, o, name);
        self.prop_values.borrow_mut().insert(key, found);
        found
    }

    fn prop_value_read(&self, d: usize, o: usize, name: &str) -> Option<(usize, usize)> {
        let prop = self.docs[d].objects[o]
            .props
            .iter()
            .find(|p| p.name == name)?;
        if let Some(range) = &prop.value {
            return self.path_object(d, o, range.clone());
        }
        if let Some(t) = self.harness_type(&prop.ty) {
            return Some((t, 0));
        }
        if o != 0 {
            return None;
        }
        // Bound by every instance of this file's type.
        let mut found: Option<(usize, usize)> = None;
        for (d2, o2) in self.instances(d, name) {
            let value = self.bound(d2, o2, name)?;
            if found.is_some_and(|f| f != value) {
                return None;
            }
            found = Some(value);
        }
        found
    }

    /// The objects that say what `name` of file `d`'s root is bound to: every
    /// object of its type. Where that object is the root of a file, what
    /// stands there is a type built on this one: it answers with its own
    /// binding, and the objects of that type answer too — all of them where
    /// the root leaves the name unbound, else those that bind it again.
    pub(super) fn instances(&self, d: usize, name: &str) -> Vec<(usize, usize)> {
        let binds = |d: usize, o: usize| {
            let bindings = &self.docs[d].objects[o].bindings;
            bindings.iter().any(|(b, _)| b == name)
        };
        let mut out = Vec::new();
        for d2 in (0..self.harness).filter(|d2| *d2 != d) {
            for (o2, object) in self.docs[d2].objects.iter().enumerate() {
                if object.ty != self.docs[d].name {
                    continue;
                }
                let root = o2 == 0;
                let bound = binds(d2, o2);
                if bound || !root {
                    out.push((d2, o2));
                }
                if root {
                    let mut built = self.instances(d2, name);
                    built.retain(|(d3, o3)| !bound || binds(*d3, *o3));
                    out.extend(built);
                }
            }
        }
        out
    }

    /// The object a value's tokens name, where they are one path.
    fn path_object(&self, d: usize, o: usize, range: Range<usize>) -> Option<(usize, usize)> {
        match self.path_value(d, o, range)? {
            Value::Object(vd, vo) => Some((vd, vo)),
            _ => None,
        }
    }

    /// What a value's tokens stand for, where they are one path.
    pub(super) fn path_value(&self, d: usize, o: usize, range: Range<usize>) -> Option<Value> {
        let tokens = &self.docs[d].tokens[range];
        let first = tokens.first()?;
        if !is_name(&first.text) {
            return None;
        }
        let mut names = vec![first.text.as_str()];
        let mut k = 1;
        while k + 1 < tokens.len() + 1 && tokens.get(k).is_some_and(|t| t.text == ".") {
            names.push(tokens.get(k + 1)?.text.as_str());
            k += 2;
        }
        if k != tokens.len() {
            return None;
        }
        let mut value = self.scope_name(d, o, names[0]);
        for name in &names[1..] {
            value = self.member_of(&value, name);
        }
        Some(value)
    }

    /// A name as code of object `o` sees it, past its own locals: the file's
    /// ids, the object's members, the root's members, the harness's
    /// singletons, the globals, the product's singletons.
    pub(super) fn scope_name(&self, d: usize, o: usize, name: &str) -> Value {
        // An id before the scope object's own names: `driver: driver` binds the id.
        if let Some(i) = self.docs[d]
            .objects
            .iter()
            .position(|object| object.id.as_deref() == Some(name))
        {
            return Value::Object(d, i);
        }
        if let Some(value) = self.member(d, o, name) {
            return value;
        }
        if o != 0
            && let Some(value) = self.member(d, 0, name)
        {
            return value;
        }
        if let Some(t) = self.harness_type(name)
            && d < self.harness
        {
            // A singleton of the harness's (`Awaited`).
            return Value::Object(t, 0);
        }
        if product::GLOBALS.contains(&name) || product::GLOBAL_FUNCTIONS.contains(&name) {
            return Value::Global(name.to_string());
        }
        if is_type(name) {
            // A singleton of the product's (`Tips`, `Theme`).
            return Value::Product(Some(name.to_string()));
        }
        if d >= self.harness || name == "parent" {
            return Value::Product(None);
        }
        Value::Unknown
    }

    /// `value.name`.
    fn member_of(&self, value: &Value, name: &str) -> Value {
        match value {
            Value::Object(d, o) => match self.member(*d, *o, name) {
                Some(Value::Prop(pd, po, p)) if pd >= self.harness => {
                    Value::Product(self.prop_type(pd, po, &p))
                }
                Some(found) => found,
                None => self.product_member(Some(self.docs[*d].objects[*o].ty.clone()), name),
            },
            Value::Prop(d, o, p) => self.product_member(self.prop_type(*d, *o, p), name),
            Value::Product(ty) => self.product_member(ty.clone(), name),
            Value::Global(g) => Value::Global(format!("{g}.{name}")),
            _ => Value::Unknown,
        }
    }

    /// `name` on something of the product's of type `ty`: a function of its
    /// QML, or a value of the type its property declares.
    fn product_member(&self, ty: Option<String>, name: &str) -> Value {
        let Some(t) = ty.as_deref().and_then(|ty| self.types.get(ty)).copied() else {
            return Value::Product(None);
        };
        match self.member(t, 0, name) {
            Some(Value::Prop(pd, po, p)) => Value::Product(self.prop_type(pd, po, &p)),
            // A function of its own, or an object of its own an alias names
            // (`filesWalk: fileWalk`).
            Some(found @ (Value::Function(..) | Value::Object(..))) => found,
            _ => Value::Product(None),
        }
    }

    /// What the head of a path stands for in `code`.
    pub(super) fn head(&mut self, code: usize, name: &str, at: usize) -> Value {
        let mut current = Some(code);
        let mut own = true;
        while let Some(c) = current {
            let (d, u, range, parent) = {
                let c = &self.codes[c];
                (c.doc, c.unit, c.range.clone(), c.parent)
            };
            let facts = self.facts_of(d, u).within(&range);
            let local = facts.local(name, at).cloned();
            let reassigned = facts.writes.iter().any(|w| {
                w.path.head == Head::Name(name.to_string())
                    && w.path.members.is_empty()
                    && matches!(w.kind, WriteKind::Value(_) | WriteKind::Constant)
                    && facts.local(name, w.path.at).map(|l| l.at) == local.as_ref().map(|l| l.at)
            });
            let unit = &self.docs[d].units[u];
            let is_param =
                parent.is_none() && unit.bound.iter().any(|(_, bound)| bound.name == name);
            // A parameter every caller hands the same object stands for that object — one named
            // whole, given no default, hidden by no local and never given another value.
            let param = parent
                .is_none()
                .then(|| unit.params.iter().position(|p| p == name))
                .flatten()
                .filter(|_| local.is_none() && !reassigned)
                .filter(|_| {
                    unit.bound
                        .iter()
                        .all(|(_, bound)| bound.name != name || bound.defaults.is_empty())
                });
            if let Some(Some(bound)) = param.and_then(|i| self.bindings.get(&(d, u, i))).cloned() {
                return if own {
                    bound
                } else {
                    Value::Captured(name.to_string(), Some(Box::new(bound)))
                };
            }
            if is_param || local.is_some() {
                // A local that names an object — the harness's or the product's — stands for
                // it: what is read through it is read when it is read. One holding a value
                // holds what was read before.
                let alias = local
                    .filter(|_| !reassigned)
                    .and_then(|l| l.init)
                    .and_then(|init| {
                        let o = self.docs[d].units[u].object;
                        self.path_value(d, o, init)
                    })
                    .map(|v| self.objectified(v))
                    .filter(object_value);
                return match (own, alias) {
                    (true, Some(alias)) => alias,
                    (true, None) => Value::Local,
                    (false, alias) => Value::Captured(name.to_string(), alias.map(Box::new)),
                };
            }
            own = false;
            current = parent;
        }
        let c = &self.codes[code];
        let o = self.docs[c.doc].units[c.unit].object;
        self.scope_name(c.doc, o, name)
    }

    /// What a path stands for, member by member.
    pub(super) fn resolve(&mut self, code: usize, path: &Path) -> Value {
        let mut value = match &path.head {
            Head::Name(name) => self.head(code, name, path.at),
            Head::Value => Value::Unknown,
        };
        for name in &path.members {
            value = match value {
                Value::Captured(_, Some(alias)) => self.member_of(&alias, name),
                other => self.member_of(&other, name),
            };
        }
        value
    }

    /// Whether `name` seen at `at` is a local of `code`, or a parameter of
    /// its unit where `code` is the unit's top code.
    pub(super) fn is_local(&mut self, code: usize, name: &str, at: usize) -> bool {
        let (d, u, range, parent) = {
            let c = &self.codes[code];
            (c.doc, c.unit, c.range.clone(), c.parent)
        };
        (parent.is_none()
            && self.docs[d].units[u]
                .bound
                .iter()
                .any(|(_, bound)| bound.name == name))
            || self.facts_of(d, u).within(&range).local(name, at).is_some()
    }
}

/// How a declared function takes an argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ArgContext {
    /// A function run in that context.
    Of(Context),
    /// An object whose `when` and `report` are readings (`StageTimer.complete`).
    Spec,
}

/// Whether a value is known to be an object — the harness's, or the
/// product's of an object type — and not a value read off one.
fn object_value(value: &Value) -> bool {
    match value {
        Value::Object(..) => true,
        Value::Product(Some(ty)) => is_type(ty),
        _ => false,
    }
}

/// The `// reach(…)` marker in the comment right above `line`.
fn marker_above(lines: &[String], line: usize) -> Option<String> {
    let mut k = line.checked_sub(1)?;
    while k > 0 {
        let text = lines.get(k - 1)?.trim();
        if !text.starts_with("//") {
            return None;
        }
        if let Some(rest) = text.strip_prefix("// reach(") {
            return Some(rest.split(')').next().unwrap_or_default().to_string());
        }
        k -= 1;
    }
    None
}
