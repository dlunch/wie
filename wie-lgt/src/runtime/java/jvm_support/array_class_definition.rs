use alloc::{borrow::Cow, boxed::Box, format, string::String, sync::Arc};
use core::fmt::{self, Debug, Formatter};

use jvm::{ArrayClassDefinition, ClassDefinition, ClassInstance, Jvm, Result as JvmResult};
use jvm_types::JavaType;

use wie_core_arm::ArmCore;
use wie_jvm_support::native::array_element_size_from_tag;
use wie_util::{Result, read_generic};

use crate::runtime::java::JavaSvcFunctions;

use super::{JavaArrayClassInstance, JavaClassDefinition};

pub struct JavaArrayClassDefinition {
    pub class: JavaClassDefinition,
    core: ArmCore,
}

impl JavaArrayClassDefinition {
    pub async fn new(core: &mut ArmCore, jvm: &Jvm, element_type_name: &str, functions: JavaSvcFunctions) -> Result<Self> {
        let class = JavaClassDefinition::new_array(core, jvm, &format!("[{element_type_name}"), functions).await?;
        Ok(Self { class, core: core.clone() })
    }

    pub fn from_class(class: JavaClassDefinition, core: &ArmCore) -> Self {
        Self { class, core: core.clone() }
    }

    fn element_type_descriptor(&self) -> String {
        let class_name = ClassDefinition::name(&self.class);
        class_name[1..].into()
    }

    pub fn element_size(&self) -> usize {
        let descriptor = self.class.descriptor().unwrap();
        let tag = read_generic(&self.core, descriptor.ptr_name + 1).unwrap();
        array_element_size_from_tag(tag)
    }

    pub fn element_type(&self) -> JavaType {
        JavaType::parse(&self.element_type_descriptor())
    }
}

#[async_trait::async_trait]
impl ArrayClassDefinition for JavaArrayClassDefinition {
    fn element_type_name(&self) -> Cow<'_, str> {
        self.element_type_descriptor().into()
    }

    async fn instantiate_array(self: Arc<Self>, jvm: &Jvm, length: usize) -> JvmResult<Arc<dyn ClassInstance>> {
        match JavaArrayClassInstance::new(&mut self.core.clone(), &self, length) {
            Ok(instance) => Ok(Arc::new(instance)),
            Err(error) => Err(jvm.exception("net/wie/WieError", &format!("Failed to instantiate array: {error}")).await),
        }
    }
}

impl Debug for JavaArrayClassDefinition {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("JavaArrayClassDefinition").field("class", &self.class).finish()
    }
}
