//! PHP type system: Zval (universal value container), ZendArray, and ZendObject implementations.

pub mod zval;

pub use zval::{Zval, ZvalType, ZvalValue};

use std::collections::HashMap;
use std::collections::HashSet;

/// PHP string (with length and hash cache)
#[derive(Debug, Clone)]
pub struct ZendString {
    pub val: String,
    pub hash: Option<u64>,
}

impl ZendString {
    pub fn new(val: String) -> Self {
        ZendString { val, hash: None }
    }

    pub fn compute_hash(&mut self) {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        self.val.hash(&mut hasher);
        self.hash = Some(hasher.finish());
    }

    pub fn get_hash(&mut self) -> u64 {
        if self.hash.is_none() {
            self.compute_hash();
        }
        self.hash.unwrap()
    }
}

/// PHP array key
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ArrayKey {
    Long(i64),
    String(String),
}

impl ArrayKey {
    pub fn to_string(&self) -> String {
        match self {
            ArrayKey::Long(l) => l.to_string(),
            ArrayKey::String(s) => s.clone(),
        }
    }
}

/// PHP array (ordered hash table)
#[derive(Debug, Clone)]
pub struct ZendArray {
    pub elements: Vec<(ArrayKey, Zval)>,
    pub next_index: usize,
}

impl ZendArray {
    pub fn new() -> Self {
        ZendArray {
            elements: Vec::new(),
            next_index: 0,
        }
    }

    pub fn insert(&mut self, key: ArrayKey, value: Zval) {
        // If key exists, update value
        for (k, v) in &mut self.elements {
            if k == &key {
                *v = value;
                return;
            }
        }
        // Otherwise insert new element
        self.elements.push((key, value));
    }

    pub fn push(&mut self, value: Zval) {
        let key = ArrayKey::Long(self.next_index as i64);
        self.next_index += 1;
        self.elements.push((key, value));
    }

    pub fn get(&self, key: &ArrayKey) -> Option<&Zval> {
        for (k, v) in &self.elements {
            if k == key {
                return Some(v);
            }
        }
        None
    }

    pub fn get_mut(&mut self, key: &ArrayKey) -> Option<&mut Zval> {
        for (k, v) in &mut self.elements {
            if k == key {
                return Some(v);
            }
        }
        None
    }

    pub fn len(&self) -> usize {
        self.elements.len()
    }

    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }
}

/// PHP object
#[derive(Debug, Clone)]
pub struct ZendObject {
    pub class_name: String,
    pub properties: HashMap<String, Zval>,
    /// Names of readonly properties
    pub readonly_props: HashSet<String>,
    /// Properties that have been initialized (for readonly check)
    pub initialized_props: HashSet<String>,
}

impl ZendObject {
    pub fn new(class_name: String) -> Self {
        ZendObject {
            class_name,
            properties: HashMap::new(),
            readonly_props: HashSet::new(),
            initialized_props: HashSet::new(),
        }
    }

    pub fn new_with_class(class_name: String, readonly_props: HashSet<String>) -> Self {
        ZendObject {
            class_name,
            properties: HashMap::new(),
            readonly_props,
            initialized_props: HashSet::new(),
        }
    }

    pub fn set_property(&mut self, name: String, value: Zval) -> Result<(), String> {
        // Check readonly: if property is readonly and already initialized, reject
        if self.readonly_props.contains(&name) && self.initialized_props.contains(&name) {
            return Err(format!(
                "Cannot modify readonly property {}::${}",
                self.class_name, name
            ));
        }
        self.initialized_props.insert(name.clone());
        self.properties.insert(name, value);
        Ok(())
    }

    /// Set a property's default value during object construction.
    /// For readonly properties, sets the value but does NOT mark as initialized,
    /// allowing the constructor to override it.
    pub fn set_default_property(&mut self, name: String, value: Zval) {
        if self.readonly_props.contains(&name) {
            // Don't mark readonly as initialized - constructor will do that
            self.properties.insert(name, value);
        } else {
            self.initialized_props.insert(name.clone());
            self.properties.insert(name, value);
        }
    }

    pub fn get_property(&self, name: &str) -> Option<&Zval> {
        self.properties.get(name)
    }

    pub fn get_property_mut(&mut self, name: &str) -> Option<&mut Zval> {
        self.properties.get_mut(name)
    }
}
