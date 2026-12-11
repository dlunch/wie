use alloc::format;

use bytemuck::Contiguous;
use wie_core_arm::{
    ArmCore, EmulatedFunction, ResultWriter, SvcId,
    stdlib::{memcpy, memmove, memset, strcat, strcmp, strcpy, strlen, strncpy, strstr},
};
use wie_util::{Result, WieError};

use super::{SVC_CATEGORY_STDLIB, svc_ids::StdlibSvcId};

pub fn register_stdlib_svc_handler(core: &mut ArmCore) -> Result<()> {
    async fn handle_stdlib_svc(core: &mut ArmCore, context: &mut (), id: SvcId) -> Result<()> {
        let (_, lr) = core.read_pc_lr()?;
        let method = StdlibSvcId::from_integer(id.0).ok_or_else(|| WieError::Unimplemented(format!("Unknown SKT stdlib import: {:#x}", id.0)))?;
        let name = match method {
            StdlibSvcId::Strcpy => return EmulatedFunction::call(&strcpy, core, context).await?.write(core, lr),
            StdlibSvcId::Strncpy => return EmulatedFunction::call(&strncpy, core, context).await?.write(core, lr),
            StdlibSvcId::Strcat => return EmulatedFunction::call(&strcat, core, context).await?.write(core, lr),
            StdlibSvcId::Strncat => "strncat",
            StdlibSvcId::Strcmp => return EmulatedFunction::call(&strcmp, core, context).await?.write(core, lr),
            StdlibSvcId::Strncmp => "strncmp",
            StdlibSvcId::Strchr => "strchr",
            StdlibSvcId::Strrchr => "strrchr",
            StdlibSvcId::Strspn => "strspn",
            StdlibSvcId::Strcspn => "strcspn",
            StdlibSvcId::Strpbrk => "strpbrk",
            StdlibSvcId::Strstr => return EmulatedFunction::call(&strstr, core, context).await?.write(core, lr),
            StdlibSvcId::Strlen => return EmulatedFunction::call(&strlen, core, context).await?.write(core, lr),
            StdlibSvcId::Strtok => "strtok",
            StdlibSvcId::Memcpy => return EmulatedFunction::call(&memcpy, core, context).await?.write(core, lr),
            StdlibSvcId::Memmove => return EmulatedFunction::call(&memmove, core, context).await?.write(core, lr),
            StdlibSvcId::Memcmp => "memcmp",
            StdlibSvcId::Memchr => "memchr",
            StdlibSvcId::Memset => return EmulatedFunction::call(&memset, core, context).await?.write(core, lr),
            StdlibSvcId::Atof => "atof",
            StdlibSvcId::Atoi => "atoi",
            StdlibSvcId::Atol => "atol",
            StdlibSvcId::Strtod => "strtod",
            StdlibSvcId::Strtol => "strtol",
            StdlibSvcId::Strtoul => "strtoul",
            StdlibSvcId::Clock => "clock",
            StdlibSvcId::Time => "time",
            StdlibSvcId::Difftime => "difftime",
            StdlibSvcId::Mktime => "mktime",
            StdlibSvcId::Localtime => "localtime",
            StdlibSvcId::Gmtime => "gmtime",
            StdlibSvcId::Pow => "pow",
            StdlibSvcId::Setlocale => "setlocale",
        };
        let registers = [core.read_param(0)?, core.read_param(1)?, core.read_param(2)?, core.read_param(3)?];
        tracing::warn!("stub {name} (slot {}, r0-r3={registers:#x?})", id.0);
        Err(WieError::Unimplemented(format!("{}: {name}", id.0)))
    }
    core.register_svc_handler(SVC_CATEGORY_STDLIB, handle_stdlib_svc, &())
}
