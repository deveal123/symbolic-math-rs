//! Symbol interning table.
//!
//! Symbols live outside the `NodePool` because they carry rarely-accessed
//! metadata (name, assumptions) and heavy cloning them into composite
//! nodes would waste space. A symbol handle is a 30-bit `SymId`; the
//! surrounding `Expr` tag says it belongs to this table.

use rustc_hash::FxHashMap;
use std::sync::Arc;

use crate::expr::{Expr, SymId, PAYLOAD_MASK};
use crate::flags::ExprFlags;

#[derive(Clone, Debug)]
pub struct SymbolInfo {
    pub name: Arc<str>,
    /// Declared assumptions on the symbol (positive, integer, etc.).
    pub flags: ExprFlags,
}

#[derive(Default)]
pub struct SymbolTable {
    infos: Vec<SymbolInfo>,
    /// name + flags -> existing SymId, so `x` with the same assumptions
    /// declared twice returns the same handle.
    by_key: FxHashMap<(Arc<str>, ExprFlags), SymId>,
}

impl SymbolTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Intern a symbol. Two calls with the same name and flags return the
    /// same `Expr`.
    pub fn intern(&mut self, name: &str, flags: ExprFlags) -> Expr {
        let name: Arc<str> = Arc::from(name);
        let key = (name.clone(), flags);
        if let Some(&id) = self.by_key.get(&key) {
            return Expr::sym(id);
        }
        let id = self.infos.len() as u32;
        assert!(
            id <= PAYLOAD_MASK,
            "SymbolTable exceeded 30-bit capacity"
        );
        self.infos.push(SymbolInfo {
            name: name.clone(),
            flags,
        });
        self.by_key.insert(key, id);
        Expr::sym(id)
    }

    pub fn info(&self, id: SymId) -> Option<&SymbolInfo> {
        self.infos.get(id as usize)
    }

    pub fn name(&self, id: SymId) -> Option<&str> {
        self.info(id).map(|i| &*i.name)
    }

    pub fn len(&self) -> usize {
        self.infos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.infos.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Tag;

    #[test]
    fn intern_dedup() {
        let mut t = SymbolTable::new();
        let x1 = t.intern("x", ExprFlags::empty());
        let x2 = t.intern("x", ExprFlags::empty());
        let y = t.intern("y", ExprFlags::empty());
        assert_eq!(x1, x2);
        assert_ne!(x1, y);
        assert_eq!(x1.tag(), Tag::Sym);
        assert_eq!(t.len(), 2);
    }

    #[test]
    fn different_assumptions_distinct() {
        let mut t = SymbolTable::new();
        let x_plain = t.intern("x", ExprFlags::empty());
        let x_pos = t.intern("x", ExprFlags::IS_POSITIVE);
        assert_ne!(x_plain, x_pos);
    }
}
