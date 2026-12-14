use alloc::format;

use bytemuck::Contiguous;
use wie_backend::System;
use wie_core_arm::{
    ArmCore, EmulatedFunction, ResultWriter, SvcId,
    stdlib::{
        atoi, atol, localtime, memchr, memcmp, memcpy, memmove, memset, strcat, strchr, strcmp, strcpy, strlen, strncat, strncmp, strncpy, strstr,
        strtok, strtol, time,
    },
};
use wie_util::{Result, WieError};

use super::{SVC_CATEGORY_STDLIB, svc_ids::StdlibSvcId};

pub fn register_stdlib_svc_handler(core: &mut ArmCore, system: &System) -> Result<()> {
    async fn handle_stdlib_svc(core: &mut ArmCore, system: &mut System, id: SvcId) -> Result<()> {
        let (_, lr) = core.read_pc_lr()?;
        let method = StdlibSvcId::from_integer(id.0).ok_or_else(|| WieError::Unimplemented(format!("Unknown SKT stdlib import: {:#x}", id.0)))?;
        let name = match method {
            StdlibSvcId::Strcpy => return EmulatedFunction::call(&strcpy, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Strncpy => return EmulatedFunction::call(&strncpy, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Strcat => return EmulatedFunction::call(&strcat, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Strncat => return EmulatedFunction::call(&strncat, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Strcmp => return EmulatedFunction::call(&strcmp, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Strncmp => return EmulatedFunction::call(&strncmp, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Strchr => return EmulatedFunction::call(&strchr, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Strrchr => "strrchr",
            StdlibSvcId::Strspn => "strspn",
            StdlibSvcId::Strcspn => "strcspn",
            StdlibSvcId::Strpbrk => "strpbrk",
            StdlibSvcId::Strstr => return EmulatedFunction::call(&strstr, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Strlen => return EmulatedFunction::call(&strlen, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Strtok => return EmulatedFunction::call(&strtok, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Memcpy => return EmulatedFunction::call(&memcpy, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Memmove => return EmulatedFunction::call(&memmove, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Memcmp => return EmulatedFunction::call(&memcmp, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Memchr => return EmulatedFunction::call(&memchr, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Memset => return EmulatedFunction::call(&memset, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Atof => "atof",
            StdlibSvcId::Atoi => return EmulatedFunction::call(&atoi, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Atol => return EmulatedFunction::call(&atol, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Strtod => "strtod",
            StdlibSvcId::Strtol => return EmulatedFunction::call(&strtol, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Strtoul => "strtoul",
            StdlibSvcId::Clock => "clock",
            StdlibSvcId::Time => return EmulatedFunction::call(&time, core, system).await?.write(core, lr),
            StdlibSvcId::Difftime => "difftime",
            StdlibSvcId::Mktime => "mktime",
            StdlibSvcId::Localtime => return EmulatedFunction::call(&localtime, core, &mut ()).await?.write(core, lr),
            StdlibSvcId::Gmtime => "gmtime",
            StdlibSvcId::Pow => "pow",
            StdlibSvcId::Setlocale => "setlocale",
        };
        let registers = [core.read_param(0)?, core.read_param(1)?, core.read_param(2)?, core.read_param(3)?];
        tracing::warn!("stub {name} (slot {}, r0-r3={registers:#x?})", id.0);
        Err(WieError::Unimplemented(format!("{}: {name}", id.0)))
    }
    core.register_svc_handler(SVC_CATEGORY_STDLIB, handle_stdlib_svc, system)
}
