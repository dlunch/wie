use alloc::vec::Vec;
use core::mem::{size_of, size_of_val};

use bytemuck::Pod;

use wipi_types::ktf::wipic::WIPICInterface;

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, write_generic};
use wie_wipi_c::{WIPICContext, WIPICMethodBody};

use crate::runtime::wipi_c::method_table::{self, get_fs_interface, get_graphics_interface};

use crate::runtime::svc_ids::WIPICTableId;

fn write_methods(core: &mut ArmCore, context: &mut dyn WIPICContext, table_id: WIPICTableId, methods: Vec<WIPICMethodBody>) -> Result<u32> {
    let address = context.alloc_raw((methods.len() * 4) as u32)?;

    let mut cursor = address;
    for (index, _) in methods.into_iter().enumerate() {
        let address = core.make_svc_stub(crate::runtime::SVC_CATEGORY_WIPIC, table_id.function_id(index as u16))?;

        write_generic(context, cursor, address)?;
        cursor += 4;
    }

    Ok(address)
}

pub fn get_wipic_knl_interface(core: &mut ArmCore) -> Result<u32> {
    let kernel_interface = method_table::get_kernel_interface(core)?;

    let address = Allocator::alloc(core, size_of_val(&kernel_interface) as u32)?;
    write_generic(core, address, kernel_interface)?;

    Ok(address)
}

pub fn get_user_memory_interface(core: &mut ArmCore) -> Result<u32> {
    let methods = method_table::get_user_memory_method_table();
    let address = Allocator::alloc(core, (methods.len() * 4) as u32)?;

    let mut cursor = address;
    for (index, _) in methods.into_iter().enumerate() {
        let address = core.make_svc_stub(crate::runtime::SVC_CATEGORY_WIPIC, WIPICTableId::UserMemory.function_id(index as u16))?;

        write_generic(core, cursor, address)?;
        cursor += 4;
    }

    Ok(address)
}

fn write_interface<T: Pod>(context: &mut dyn WIPICContext, interface: T) -> Result<u32> {
    let address = context.alloc_raw(size_of_val(&interface) as u32)?;
    write_generic(context, address, interface)?;

    Ok(address)
}

pub async fn get_wipic_interfaces(core: &mut ArmCore, context: &mut dyn WIPICContext) -> Result<u32> {
    tracing::trace!("get_wipic_interfaces");

    let graphics_interface = get_graphics_interface(core)?;
    let fs_interface = get_fs_interface(core)?;

    let util_interface = write_methods(core, context, WIPICTableId::Util, method_table::get_util_method_table())?;
    let misc_interface = write_methods(core, context, WIPICTableId::Misc, method_table::get_misc_method_table())?;
    let graphics_interface = write_interface(context, graphics_interface)?;
    let interface_3 = write_methods(core, context, WIPICTableId::Interface3, method_table::get_im_method_table())?;
    let database_interface = write_methods(core, context, WIPICTableId::Database, method_table::get_database_method_table())?;
    let interface_5 = write_methods(core, context, WIPICTableId::Interface5, method_table::get_plugin_method_table())?;
    let fs_interface = write_interface(context, fs_interface)?;
    let interface_7 = write_methods(core, context, WIPICTableId::Interface7, method_table::get_stub_method_table(7))?;
    let uic_interface = write_methods(core, context, WIPICTableId::Uic, method_table::get_uic_method_table())?;
    let media_interface = write_methods(core, context, WIPICTableId::Media, method_table::get_media_method_table())?;
    let net_interface = write_methods(core, context, WIPICTableId::Net, method_table::get_net_method_table())?;
    let phone_interface = write_methods(core, context, WIPICTableId::Phone, method_table::get_phone_method_table())?;
    let interface_12 = write_methods(core, context, WIPICTableId::Interface12, method_table::get_unk12_method_table())?;
    let interface_13 = write_methods(core, context, WIPICTableId::Interface13, method_table::get_stub_method_table(13))?;
    let interface_14 = write_methods(core, context, WIPICTableId::Interface14, method_table::get_stub_method_table(14))?;
    let interface_15 = write_methods(core, context, WIPICTableId::Interface15, method_table::get_stub_method_table(15))?;
    let interface_16 = write_methods(core, context, WIPICTableId::Interface16, method_table::get_stub_method_table(16))?;

    let interface = WIPICInterface {
        util_interface,
        misc_interface,
        graphics_interface,
        interface_3,
        database_interface,
        interface_5,
        fs_interface,
        interface_7,
        uic_interface,
        media_interface,
        net_interface,
        interface_11: phone_interface,
        interface_12,
        interface_13,
        interface_14,
        interface_15,
        interface_16,
    };

    let address = context.alloc_raw(size_of::<WIPICInterface>() as u32)?;

    write_generic(context, address, interface)?;

    Ok(address)
}
