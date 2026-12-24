use alloc::{sync::Arc, vec};
use core::{
    fmt::{self, Debug, Formatter},
    hash::{Hash, Hasher},
    mem::size_of,
    ops::Range,
};

use jvm::{ClassDefinition, ClassInstance, Field, JavaValue, Result as JvmResult};
use jvm_types::{FieldAccessFlags, JavaType};
use wipi_types::lgt::java::LgtJavaClassInstance as RawJavaClassInstance;

use wie_core_arm::{Allocator, ArmCore};
use wie_jvm_support::native::NativeJavaValueCodec;
use wie_util::{ByteRead, ByteWrite, Result, read_generic, write_generic};

use crate::runtime::java::abi::{CLASS_NATIVE_NAME_FIELD, WORD_FIELD_DESCRIPTOR};

use super::{JavaClassDefinition, JavaField, JavaReferenceField, LgtJvmWord, value::JavaValueCodec};

pub struct JavaClassInstance {
    pub ptr_raw: u32,
    core: ArmCore,
}

impl JavaClassInstance {
    pub fn from_raw(ptr_raw: u32, core: &ArmCore) -> Self {
        Self { ptr_raw, core: core.clone() }
    }

    pub fn new(core: &mut ArmCore, class: &JavaClassDefinition) -> Result<Self> {
        Self::instantiate(core, class, class.instance_field_word_count()? * size_of::<LgtJvmWord>())
    }

    pub fn instantiate(core: &mut ArmCore, class: &JavaClassDefinition, storage_size: usize) -> Result<Self> {
        let ptr_raw = Allocator::alloc(core, size_of::<RawJavaClassInstance>() as u32)?;
        let runtime_storage_size = class.runtime_field_word_count()? * size_of::<LgtJvmWord>();
        let allocated_storage_size = (storage_size + runtime_storage_size).max(size_of::<LgtJvmWord>());
        let ptr_fields = Allocator::alloc(core, allocated_storage_size as u32)?;
        core.write_bytes(ptr_fields, &vec![0; allocated_storage_size])?;

        write_generic(
            core,
            ptr_raw,
            RawJavaClassInstance {
                ptr_dispatch_table: class.ptr_vtable()?,
                unk1: 0,
                ptr_fields,
            },
        )?;

        Ok(Self::from_raw(ptr_raw, core))
    }

    pub fn destroy_with_storage(&self, storage_size: usize) -> Result<()> {
        let mut core = self.core.clone();
        let ptr_fields = self.ptr_fields()?;
        let allocated_storage_size = self.allocated_storage_size(storage_size)?;
        Allocator::free(&mut core, ptr_fields, allocated_storage_size as u32)?;
        Allocator::free(&mut core, self.ptr_raw, size_of::<RawJavaClassInstance>() as u32)
    }

    pub fn guest_ranges(&self, storage_size: usize) -> Result<[Range<u32>; 2]> {
        let ptr_fields = self.ptr_fields()?;
        Ok([
            self.ptr_raw..self.ptr_raw + size_of::<RawJavaClassInstance>() as u32,
            ptr_fields..ptr_fields + self.allocated_storage_size(storage_size)? as u32,
        ])
    }

    fn allocated_storage_size(&self, storage_size: usize) -> Result<usize> {
        let runtime_storage_size = self.class()?.runtime_field_word_count()? * size_of::<LgtJvmWord>();
        Ok((storage_size + runtime_storage_size).max(size_of::<LgtJvmWord>()))
    }

    pub fn class(&self) -> Result<JavaClassDefinition> {
        let raw: RawJavaClassInstance = read_generic(&self.core, self.ptr_raw)?;
        let ptr_class = read_generic(&self.core, raw.ptr_dispatch_table)?;
        Ok(JavaClassDefinition::from_raw(ptr_class, &self.core))
    }

    pub fn ptr_fields(&self) -> Result<u32> {
        let raw: RawJavaClassInstance = read_generic(&self.core, self.ptr_raw)?;
        Ok(raw.ptr_fields)
    }

    pub fn storage_address(&self, byte_offset: usize) -> Result<u32> {
        Ok(self.ptr_fields()? + byte_offset as u32)
    }

    pub fn storage_size(&self) -> Result<usize> {
        Ok(self.class()?.instance_field_word_count()? * size_of::<LgtJvmWord>())
    }

    fn field_address(&self, word_index: u32) -> Result<u32> {
        let index = word_index as i32;
        let word_index = if index < 0 {
            // Native subclasses have different fixed sizes, so bind runtime tags to the receiver's tail.
            self.class()?.instance_field_word_count()? + index.unsigned_abs() as usize - 1
        } else {
            word_index as usize
        };
        self.storage_address(word_index * size_of::<LgtJvmWord>())
    }
}

#[async_trait::async_trait]
impl ClassInstance for JavaClassInstance {
    fn destroy(&self) {
        let class = self.class().unwrap();
        // The LGT ABI reads a class's static fields right behind the fields of its java/lang/Class object. Binding the object
        // therefore moves its fields into storage that the class owns and keeps using, and sets the native class name.
        if class.name() == "java/lang/Class" {
            let native_name = class.field(CLASS_NATIVE_NAME_FIELD, WORD_FIELD_DESCRIPTOR, false).unwrap();
            if !matches!(self.get_field(&*native_name).unwrap(), JavaValue::Int(0)) {
                Allocator::free(&mut self.core.clone(), self.ptr_raw, size_of::<RawJavaClassInstance>() as u32).unwrap();
                return;
            }
        }

        let storage_size = self.storage_size().unwrap();
        self.destroy_with_storage(storage_size).unwrap();
    }

    fn identity(&self) -> usize {
        self.ptr_raw as usize
    }

    fn shallow_clone(&self) -> JvmResult<Arc<dyn ClassInstance>> {
        let class = self.class().unwrap();
        let storage_size = self.storage_size().unwrap();
        let mut core = self.core.clone();
        let instance = Self::instantiate(&mut core, &class, storage_size).unwrap();
        let runtime_storage_size = class.runtime_field_word_count().unwrap() * size_of::<LgtJvmWord>();
        let mut fields = vec![0; (storage_size + runtime_storage_size).max(size_of::<LgtJvmWord>())];
        core.read_bytes(self.ptr_fields().unwrap(), &mut fields).unwrap();
        core.write_bytes(instance.ptr_fields().unwrap(), &fields).unwrap();
        Ok(Arc::new(instance))
    }

    fn class_definition(&self) -> Arc<dyn ClassDefinition> {
        Arc::new(self.class().unwrap())
    }

    fn equals(&self, other: &dyn ClassInstance) -> JvmResult<bool> {
        Ok(other
            .as_any()
            .downcast_ref::<JavaClassInstance>()
            .is_some_and(|other| self.ptr_raw == other.ptr_raw))
    }

    fn get_field(&self, field: &dyn Field) -> JvmResult<JavaValue> {
        debug_assert!(!field.access_flags().contains(FieldAccessFlags::STATIC));
        let field_type = JavaType::parse(&field.descriptor());
        let word_index = if let Some(field) = field.as_any().downcast_ref::<JavaField>() {
            field.word_index().unwrap()
        } else {
            field.as_any().downcast_ref::<JavaReferenceField>().unwrap().word_index
        };
        let address = self.field_address(word_index).unwrap();
        let low = read_generic(&self.core, address).unwrap();
        let codec = JavaValueCodec::new(&self.core);

        Ok(if matches!(field_type, JavaType::Long | JavaType::Double) {
            let high = read_generic(&self.core, address + 4).unwrap();
            codec.decode_wide(low, high, &field_type)
        } else {
            codec.decode_word(low, &field_type)
        })
    }

    fn put_field(&self, field: &dyn Field, value: JavaValue) -> JvmResult<()> {
        let mut core = self.core.clone();
        debug_assert!(!field.access_flags().contains(FieldAccessFlags::STATIC));
        let word_index = if let Some(field) = field.as_any().downcast_ref::<JavaField>() {
            field.word_index().unwrap()
        } else {
            field.as_any().downcast_ref::<JavaReferenceField>().unwrap().word_index
        };
        let address = self.field_address(word_index).unwrap();
        let codec = JavaValueCodec::new(&self.core);

        if matches!(value, JavaValue::Long(_) | JavaValue::Double(_)) {
            let (low, high) = codec.encode_wide(&value);
            write_generic(&mut core, address, low).unwrap();
            write_generic(&mut core, address + 4, high).unwrap();
        } else {
            write_generic(&mut core, address, codec.encode_word(&value)).unwrap();
        }
        Ok(())
    }
}

impl Debug for JavaClassInstance {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{:#x}", self.ptr_raw)
    }
}

impl Hash for JavaClassInstance {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.ptr_raw.hash(state);
    }
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, sync::Arc};
    use core::{
        mem::size_of,
        sync::atomic::{AtomicBool, Ordering},
    };

    use jvm::{ClassInstance, runtime::JavaLangString};
    use wipi_types::lgt::java::{LgtJavaClassFieldStorage as RawJavaClassFieldStorage, LgtJavaClassInstance as RawJavaClassInstance};

    use test_utils::TestPlatform;
    use wie_backend::{DefaultTaskRunner, Options, System};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_jvm_support::JvmSupport;
    use wie_util::Result;

    use crate::runtime::{
        LgtJvmSupport,
        java::jvm_support::{JavaClassDefinition, LgtJvmImplementation, LgtJvmWord},
    };

    #[test]
    fn cloned_thread_keeps_its_runtime_fields_and_is_rooted_by_a_guest_register() -> Result<()> {
        let system = System::new(Box::new(TestPlatform::new()), "", "", DefaultTaskRunner);
        let task_system = system.clone();
        let done = Arc::new(AtomicBool::new(false));
        let task_done = done.clone();
        system.spawn(async move || {
            let mut core = ArmCore::new(Options::default())?;
            Allocator::init(&mut core)?;
            let mut registers = core.save_context();
            registers.sp = Allocator::alloc(&mut core, 0x100)? + 0x100;
            core.restore_context(&registers);
            let jvm = LgtJvmSupport::init(&mut core, &task_system, None, &[]).await?;

            let copied = {
                let _frame = jvm.push_native_frame(&[]);
                let original = {
                    let _frame = jvm.push_native_frame(&[]);
                    let name = JavaLangString::from_rust_string(&jvm, "copied thread").await.unwrap();
                    jvm.new_class("java/lang/Thread", "(Ljava/lang/String;)V", (name,)).await.unwrap()
                };
                let copied = jvm.shallow_clone(&original).unwrap();
                // Only the copy remains rooted, so its runtime fields must retain the name.
                jvm.collect_garbage().unwrap();
                let thread_name: Arc<dyn ClassInstance> = jvm
                    .invoke_virtual(&copied, "java/lang/Thread", "getName", "()Ljava/lang/String;", ())
                    .await
                    .unwrap();
                assert_eq!(JavaLangString::to_rust_string(&jvm, &thread_name).await.unwrap(), "copied thread");
                copied
            };
            // Guest code may hold the only reference in a register.
            let mut registers = core.save_context();
            registers.r4 = copied.identity() as u32;
            core.restore_context(&registers);
            assert_eq!(
                jvm.collect_garbage().unwrap(),
                0,
                "A guest register must keep the copied thread reachable"
            );
            registers.r4 = 0;
            core.restore_context(&registers);
            assert!(
                jvm.collect_garbage().unwrap() >= 3,
                "The copied thread, name and character array must be released"
            );
            task_done.store(true, Ordering::Relaxed);
            Ok(())
        });
        while !done.load(Ordering::Relaxed) {
            system.tick()?;
        }
        Ok(())
    }

    #[test]
    fn destroying_a_bound_class_object_keeps_the_static_fields_of_its_class() -> Result<()> {
        let system = System::new(Box::new(TestPlatform::new()), "", "", DefaultTaskRunner);
        let done = Arc::new(AtomicBool::new(false));
        let done_clone = done.clone();
        let system_clone = system.clone();

        system.spawn(async move || {
            let mut core = ArmCore::new(Options::default())?;
            Allocator::init(&mut core)?;

            let mut context = core.save_context();
            let stack = Allocator::alloc(&mut core, 0x1000)?;
            context.sp = stack + 0x1000;
            core.restore_context(&context);

            let implementation = LgtJvmImplementation::new(&mut core)?;
            let jvm = JvmSupport::new_jvm(&system_clone, None, Box::new([]), &[], implementation).await?;

            let class = jvm.resolve_class("java/lang/Character").await.unwrap();
            let definition = class.definition.as_any().downcast_ref::<JavaClassDefinition>().unwrap();
            let class_object = class.java_class();
            definition.bind_class_object_storage(&jvm, &class_object).await?;

            class_object.destroy();

            let descriptor = definition.descriptor()?;
            let class_fields_size = size_of::<RawJavaClassFieldStorage>() + descriptor.static_field_word_count as usize * size_of::<LgtJvmWord>();
            assert!(Allocator::is_allocated(&core, descriptor.ptr_class_fields, class_fields_size as u32)?);
            assert!(!Allocator::is_allocated(
                &core,
                class_object.identity() as u32,
                size_of::<RawJavaClassInstance>() as u32
            )?);

            done_clone.store(true, Ordering::Relaxed);
            Ok(())
        });

        while !done.load(Ordering::Relaxed) {
            system.tick()?;
        }
        Ok(())
    }
}
