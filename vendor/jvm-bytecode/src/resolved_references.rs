use alloc::{
    boxed::Box,
    sync::{Arc, Weak},
};

use once_cell::race::OnceBox;

use classfile::AttributeInfoCode;
use jvm::{ResolvedField, ResolvedInstanceField, ResolvedMethod, ResolvedVirtualMethod, Result};

// What the instructions of one bytecode body resolved, one slot per instruction, filled after the first successful resolution
// (JVMS 5.4.3). Entries that hold a class are weak: the VM's resolution cache owns them, and the class owns this method. An
// instance field is held as is, as the field implementations reachable from bytecode refer to no class.
#[derive(Debug, Default)]
pub struct ResolvedReferences(Box<[OnceBox<ResolvedReference>]>);

enum ResolvedReference {
    Field(ResolvedInstanceField),
    StaticField(Weak<ResolvedField>),
    Method(Weak<ResolvedMethod>),
    VirtualMethod(Weak<ResolvedVirtualMethod>),
}

impl ResolvedReferences {
    pub fn new(code: &AttributeInfoCode) -> Self {
        Self(code.code.iter().map(|_| OnceBox::new()).collect())
    }

    // inlined so an instance field hit in the interpreter loop stays a load and a compare
    #[inline]
    pub fn field(&self, index: usize) -> Option<&ResolvedInstanceField> {
        match self.0[index].get() {
            Some(ResolvedReference::Field(field)) => Some(field),
            _ => None,
        }
    }

    pub fn static_field(&self, index: usize) -> Option<Arc<ResolvedField>> {
        match self.0[index].get() {
            Some(ResolvedReference::StaticField(field)) => field.upgrade(),
            _ => None,
        }
    }

    pub fn method(&self, index: usize) -> Option<Arc<ResolvedMethod>> {
        match self.0[index].get() {
            Some(ResolvedReference::Method(method)) => method.upgrade(),
            _ => None,
        }
    }

    pub fn virtual_method(&self, index: usize) -> Option<Arc<ResolvedVirtualMethod>> {
        match self.0[index].get() {
            Some(ResolvedReference::VirtualMethod(method)) => method.upgrade(),
            _ => None,
        }
    }

    // Called when the instruction's slot is empty; a concurrent resolution of the same instruction may publish first.
    pub async fn resolve_field(&self, index: usize, resolve: impl Future<Output = Result<ResolvedInstanceField>>) -> Result<&ResolvedInstanceField> {
        let field = resolve.await?;

        match self.0[index].get_or_init(|| Box::new(ResolvedReference::Field(field))) {
            ResolvedReference::Field(field) => Ok(field),
            _ => unreachable!("an instruction resolves one kind of reference"),
        }
    }

    // Also called when the slot's entry is gone, which leaves the slot as it is and resolves on each execution.
    pub async fn resolve_static_field(&self, index: usize, resolve: impl Future<Output = Result<Arc<ResolvedField>>>) -> Result<Arc<ResolvedField>> {
        let field = resolve.await?;
        self.0[index].get_or_init(|| Box::new(ResolvedReference::StaticField(Arc::downgrade(&field))));

        Ok(field)
    }

    pub async fn resolve_method(&self, index: usize, resolve: impl Future<Output = Result<Arc<ResolvedMethod>>>) -> Result<Arc<ResolvedMethod>> {
        let method = resolve.await?;
        self.0[index].get_or_init(|| Box::new(ResolvedReference::Method(Arc::downgrade(&method))));

        Ok(method)
    }

    pub async fn resolve_virtual_method(
        &self,
        index: usize,
        resolve: impl Future<Output = Result<Arc<ResolvedVirtualMethod>>>,
    ) -> Result<Arc<ResolvedVirtualMethod>> {
        let method = resolve.await?;
        self.0[index].get_or_init(|| Box::new(ResolvedReference::VirtualMethod(Arc::downgrade(&method))));

        Ok(method)
    }
}
