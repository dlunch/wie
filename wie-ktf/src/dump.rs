use alloc::{format, string::ToString, vec, vec::Vec};

use wie_backend::extract_zip;
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteRead, Result, WieError};

use crate::{
    adf::{ClientBin, ClientBinLayout, KtfAdf, archive_file, find_client_bin},
    emulator::IMAGE_BASE,
    runtime::init::map_client_bin,
};

pub async fn dump_image(zip: &[u8]) -> Result<Vec<u8>> {
    let files = extract_zip(zip)?;

    let adf_bytes = archive_file(&files, "__adf__").ok_or_else(|| WieError::FatalError("Missing __adf__ in KTF archive".to_string()))?;
    let adf = KtfAdf::parse(adf_bytes);
    if adf.aid.is_empty() {
        return Err(WieError::FatalError("Missing AID in __adf__".to_string()));
    }

    let jar_filename = format!("{}.jar", adf.aid);
    let jar = archive_file(&files, &jar_filename).ok_or_else(|| WieError::FatalError(format!("Missing {jar_filename} in KTF archive")))?;

    let (client_bin_name, data) = find_client_bin(jar)?;
    let mut binary = ClientBin::parse(&client_bin_name, data)?;

    let mut core = ArmCore::new(wie_backend::Options::default())?;
    Allocator::init(&mut core)?;
    let total = map_client_bin(&mut core, &mut binary)?;

    if let ClientBinLayout::SelfRelocating = binary.layout {
        let bss_size = binary.bss_size;
        let mut thread_core = core.clone();
        core.run_in_thread(async move || thread_core.run_function(IMAGE_BASE + 1, &[bss_size]).await)?
            .await?;
    }

    let mut buf = vec![0u8; total];
    let read = core.read_bytes(IMAGE_BASE, &mut buf)?;
    if read != total {
        return Err(WieError::FatalError(format!("Short read from IMAGE_BASE: expected {total}, got {read}")));
    }

    Ok(buf)
}
