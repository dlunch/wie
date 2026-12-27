use alloc::{boxed::Box, collections::BTreeSet, format, sync::Arc, vec::Vec};
use core::mem::size_of;

use jvm::{ClassDefinition, Jvm};
use jvm_types::{FieldAccessFlags, MethodAccessFlags};
use wipi_types::ktf::{
    java::{JavaClass, JavaClassDescriptor, JavaFieldDefinition, JavaMethodDefinition},
    mn::{MnClassTable, MnImageDescriptor},
};

use wie_core_arm::ArmCore;
use wie_jvm_support::JvmSupport;
use wie_util::{Result, WieError, read_generic, read_null_terminated_table, write_generic};

use crate::runtime::{
    SVC_CATEGORY_MN,
    image::IMAGE_BASE,
    java::{
        interface::register_native_class,
        jvm_support::{JavaArrayClassDefinition, JavaClassDefinition, KtfJvmSupport},
    },
    svc_ids::MnSvcId,
};

pub async fn link_classes(core: &mut ArmCore, jvm: &Jvm, image: MnImageDescriptor) -> Result<()> {
    let table: MnClassTable = read_generic(core, image.ptr_class_table)?;
    tracing::debug!("Linking {} MN classes", table.class_count);

    let mut classes = Vec::new();
    let mut seen_classes = BTreeSet::new();
    for index in 0..table.bucket_count {
        let ptr_class: u32 = read_generic(core, table.ptr_buckets + index * size_of::<u32>() as u32)?;
        if ptr_class != 0 && seen_classes.insert(ptr_class) {
            classes.push(ptr_class);
        }
    }
    if classes.len() != table.class_count as usize {
        return Err(WieError::FatalError(format!(
            "KTF MN class table declares {} classes but contains {} distinct bucket entries",
            table.class_count,
            classes.len()
        )));
    }

    let mut linking = BTreeSet::new();
    for ptr_class in classes {
        link_class(core, jvm, image, ptr_class, &mut linking).await?;
    }
    Ok(())
}

#[allow(clippy::double_must_use)]
#[async_recursion::async_recursion]
async fn link_class(core: &mut ArmCore, jvm: &Jvm, image: MnImageDescriptor, ptr_class: u32, linking: &mut BTreeSet<u32>) -> Result<()> {
    if ptr_class == 0 {
        return Ok(());
    }
    let raw: JavaClass = read_generic(core, ptr_class)?;
    if raw.ptr_vtable != 0 {
        return Ok(());
    }
    if !linking.insert(ptr_class) {
        return Err(WieError::FatalError(format!("Circular MN class dependency at {ptr_class:#x}")));
    }

    let class = JavaClassDefinition::from_raw(ptr_class, core);
    let mut descriptor: JavaClassDescriptor = read_generic(core, raw.ptr_descriptor)?;
    descriptor.ptr_parent_class = link_reference(core, jvm, image, descriptor.ptr_parent_class, linking).await?;
    for index in 0..u32::from(descriptor.interface_count) {
        let slot = descriptor.ptr_interfaces + index * size_of::<u32>() as u32;
        let reference = read_generic(core, slot)?;
        let interface = link_reference(core, jvm, image, reference, linking).await?;
        write_generic(core, slot, interface)?;
    }

    let is_array = class.is_array()?;
    if is_array {
        descriptor.ptr_fields_or_element_type = link_reference(core, jvm, image, descriptor.ptr_fields_or_element_type, linking).await?;
    } else {
        // MN offsets start at the first field declared by this class.
        let inherited_size = if descriptor.ptr_parent_class == 0 {
            0
        } else {
            JavaClassDefinition::from_raw(descriptor.ptr_parent_class, core).field_size()? as u16
        };
        descriptor.fields_size += inherited_size;
        if descriptor.ptr_fields_or_element_type != 0 {
            for ptr_field in read_null_terminated_table(core, descriptor.ptr_fields_or_element_type)? {
                let mut field: JavaFieldDefinition = read_generic(core, ptr_field)?;
                let flags = FieldAccessFlags::from_bits_truncate(field.access_flags as u16);
                if !flags.contains(FieldAccessFlags::STATIC) {
                    if inherited_size != 0 {
                        field.offset_or_value += u32::from(inherited_size);
                        write_generic(core, ptr_field, field)?;
                    }
                } else if flags.contains(FieldAccessFlags::FINAL)
                    && field.offset_or_value != 0
                    && !(IMAGE_BASE..image.ptr_got_end).contains(&field.offset_or_value)
                    && KtfJvmSupport::read_name(core, field.ptr_name)?.descriptor() == "Ljava/lang/String;"
                {
                    // The compiler leaves host addresses in ConstantValue slots. Compiled
                    // accesses use the separate inline literal pool. JVM reads return null.
                    field.offset_or_value = 0;
                    write_generic(core, ptr_field, field)?;
                }
            }
        }

        for method in class.methods()? {
            let mut raw_method: JavaMethodDefinition = read_generic(core, method.ptr_raw)?;
            if MethodAccessFlags::from_bits_truncate(raw_method.access_flags).contains(MethodAccessFlags::NATIVE) {
                // The image stores the entry that takes an argument array in the field of the Java entry.
                raw_method.fn_body_native_or_exception_table = raw_method.fn_body;
                raw_method.fn_body = core.make_svc_stub(SVC_CATEGORY_MN, MnSvcId::CallNative)?;
                write_generic(core, method.ptr_raw, raw_method)?;
            }
        }
    }
    write_generic(core, raw.ptr_descriptor, descriptor)?;
    class.build_vtable(core)?;

    let class: Arc<dyn ClassDefinition> = if is_array {
        Arc::new(JavaArrayClassDefinition::from_raw(ptr_class, core))
    } else {
        Arc::new(class)
    };
    let _frame = jvm.push_native_frame(&[]);
    register_native_class(jvm, class).await?;
    linking.remove(&ptr_class);
    Ok(())
}

async fn link_reference(core: &mut ArmCore, jvm: &Jvm, image: MnImageDescriptor, reference: u32, linking: &mut BTreeSet<u32>) -> Result<u32> {
    if reference & 1 == 0 {
        link_class(core, jvm, image, reference, linking).await?;
        return Ok(reference);
    }

    let name = super::read_symbol(core, image.ptr_symbols, reference)?;
    match jvm.resolve_class(&name).await {
        Ok(class) => KtfJvmSupport::class_definition_raw(&*class.definition),
        Err(error) => Err(JvmSupport::to_wie_err(jvm, error).await),
    }
}
