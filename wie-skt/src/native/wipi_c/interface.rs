use bytemuck::{Pod, Zeroable};
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, write_generic};
use wie_wipi_c::WIPICMethodBody;
use wipi_types::{
    skt::wipic::{ApiLinkTable, StdApiLinkTable},
    wipic::TargetPtr,
};

use super::method_table;
use crate::native::{
    SVC_CATEGORY_STDLIB, SVC_CATEGORY_WIPIC,
    svc_ids::{StdlibSvcId, WIPICTableId},
};

fn write_methods<const N: usize>(core: &mut ArmCore, table_id: WIPICTableId, methods: [WIPICMethodBody; N]) -> Result<u32> {
    let address = Allocator::alloc(core, (methods.len() * size_of::<TargetPtr>()) as u32)?;
    for (index, _) in methods.into_iter().enumerate() {
        let entry = core.make_svc_stub(SVC_CATEGORY_WIPIC, table_id.function_id(index as u16))?;
        write_generic(core, address + (index * size_of::<TargetPtr>()) as u32, entry)?;
    }
    Ok(address)
}

fn write_interface<T: Pod>(core: &mut ArmCore, interface: T) -> Result<u32> {
    let address = Allocator::alloc(core, size_of::<T>() as u32)?;
    write_generic(core, address, interface)?;
    Ok(address)
}

pub fn install_wipic_interfaces(core: &mut ArmCore, root: u32) -> Result<()> {
    let kernel = method_table::get_kernel_interface(core)?;
    let graphics = method_table::get_graphics_interface(core)?;
    let fs = method_table::get_fs_interface(core)?;
    let stdlib = StdApiLinkTable {
        strcpy: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strcpy as u32)?,
        strncpy: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strncpy as u32)?,
        strcat: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strcat as u32)?,
        strncat: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strncat as u32)?,
        strcmp: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strcmp as u32)?,
        strncmp: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strncmp as u32)?,
        strchr: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strchr as u32)?,
        strrchr: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strrchr as u32)?,
        strspn: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strspn as u32)?,
        strcspn: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strcspn as u32)?,
        strpbrk: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strpbrk as u32)?,
        strstr: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strstr as u32)?,
        strlen: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strlen as u32)?,
        strtok: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strtok as u32)?,
        memcpy: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Memcpy as u32)?,
        memmove: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Memmove as u32)?,
        memcmp: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Memcmp as u32)?,
        memchr: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Memchr as u32)?,
        memset: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Memset as u32)?,
        atof: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Atof as u32)?,
        atoi: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Atoi as u32)?,
        atol: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Atol as u32)?,
        strtod: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strtod as u32)?,
        strtol: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strtol as u32)?,
        strtoul: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Strtoul as u32)?,
        clock: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Clock as u32)?,
        time: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Time as u32)?,
        difftime: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Difftime as u32)?,
        mktime: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Mktime as u32)?,
        localtime: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Localtime as u32)?,
        gmtime: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Gmtime as u32)?,
        pow: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Pow as u32)?,
        setlocale: core.make_svc_stub(SVC_CATEGORY_STDLIB, StdlibSvcId::Setlocale as u32)?,
    };
    let links = ApiLinkTable {
        kernel: write_interface(core, kernel)?,
        graphics: write_interface(core, graphics)?,
        database: write_methods(core, WIPICTableId::Database, method_table::get_database_method_table())?,
        filesystem: write_interface(core, fs)?,
        misc: write_methods(core, WIPICTableId::Misc, method_table::get_misc_method_table())?,
        network: write_methods(core, WIPICTableId::Net, method_table::get_net_method_table())?,
        util: write_methods(core, WIPICTableId::Util, method_table::get_util_method_table())?,
        media: write_methods(core, WIPICTableId::Media, method_table::get_media_method_table())?,
        ui: write_methods(core, WIPICTableId::Uic, method_table::get_uic_method_table())?,
        serial: write_methods(core, WIPICTableId::Serial, method_table::get_serial_method_table())?,
        phone: write_methods(core, WIPICTableId::Phone, method_table::get_phone_method_table())?,
        terminal_resources: write_methods(core, WIPICTableId::TerminalResources, method_table::get_terminal_resources_method_table())?,
        io: write_methods(core, WIPICTableId::Io, method_table::get_io_method_table())?,
        reserved54: write_methods(core, WIPICTableId::Reserved54, method_table::get_reserved54_method_table())?,
        stdlib: write_interface(core, stdlib)?,
        // In this layout these groups hold the HI Micro3D sub-tables.
        reserved55: write_methods(core, WIPICTableId::Micro3DActTable, method_table::get_micro3d_act_table_method_table())?,
        wide: write_methods(core, WIPICTableId::Micro3DAtrans3i, method_table::get_micro3d_atrans3i_method_table())?,
        reserved49: write_methods(core, WIPICTableId::Micro3DFigure, method_table::get_micro3d_figure_method_table())?,
        reserved50: write_methods(core, WIPICTableId::Micro3DM3d, method_table::get_micro3d_m3d_method_table())?,
        reserved51: write_methods(core, WIPICTableId::Micro3DRender, method_table::get_micro3d_render_method_table())?,
        reserved52: write_methods(core, WIPICTableId::Micro3DTexture, method_table::get_micro3d_texture_method_table())?,
        reserved53: write_methods(core, WIPICTableId::Micro3DUtil3d, method_table::get_micro3d_util3d_method_table())?,
        unk75: write_methods(core, WIPICTableId::Micro3DVec3i, method_table::get_micro3d_vec3i_method_table())?,
        unk76: write_methods(
            core,
            WIPICTableId::Micro3DWorld,
            method_table::get_stub_method_table("OEMC_Micro3D_World"),
        )?,
        ..Zeroable::zeroed()
    };
    write_generic(core, root, links)
}
