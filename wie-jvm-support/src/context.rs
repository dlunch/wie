use alloc::boxed::Box;

use jvm::{JavaError, Jvm, Result as JvmResult};
use jvm_class_proto::{JavaClassProto, MethodBody};

use wie_backend::System;

use crate::JvmSupport;

#[derive(Clone)]
pub struct WieJvmContext {
    system: System,
}

impl WieJvmContext {
    pub fn new(system: &System) -> Self {
        Self { system: system.clone() }
    }

    pub fn system(&self) -> &System {
        &self.system
    }

    pub fn spawn(&self, jvm: &Jvm, callback: Box<dyn MethodBody<JavaError, WieJvmContext>>) -> JvmResult<()> {
        let jvm = jvm.clone();
        let context = self.clone();
        self.system.spawn(async move || {
            if let Err(error) = callback.call(&jvm, context, Box::new([])).await {
                return Err(JvmSupport::to_wie_err(&jvm, error).await);
            }

            Ok(())
        });

        Ok(())
    }
}

pub type WieJavaClassProto = JavaClassProto<WieJvmContext>;
