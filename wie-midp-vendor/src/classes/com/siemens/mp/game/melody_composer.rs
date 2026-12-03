use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use super::Melody;

const MAX_MELODY_LENGTH: i32 = 255;

const BPM: i32 = 60;
pub const NO_TONE: i32 = 59;
pub const TONE_A4: i32 = 57;
pub const TONE_C0: i32 = 0;
pub const TONE_MARK: i32 = 64;
pub const TONE_PAUSE: i32 = 58;
pub const TONE_REPEAT: i32 = 61;
pub const TONE_REPEAT_MARK: i32 = 65;
pub const TONE_REPEV: i32 = 62;
pub const TONE_REPEV_MARK: i32 = 66;
pub const TONE_REPON: i32 = 63;
pub const TONE_REPON_MARK: i32 = 67;
pub const TONE_STOP: i32 = 60;
pub const TONELENGTH_1_1: i32 = 0;
pub const TONELENGTH_DOTTED_1_1: i32 = 7;
pub const TONELENGTH_DOTTED_1_64: i32 = 13;

// class com.siemens.mp.game.MelodyComposer
#[java_class(name = "com/siemens/mp/game/MelodyComposer", public)]
pub struct MelodyComposer {
    #[field(public, static, final)]
    BPM: i32,
    #[field(public, static, final)]
    NO_TONE: i32,
    #[field(public, static, final)]
    TONE_A0: i32,
    #[field(public, static, final)]
    TONE_A1: i32,
    #[field(public, static, final)]
    TONE_A2: i32,
    #[field(public, static, final)]
    TONE_A3: i32,
    #[field(public, static, final)]
    TONE_A4: i32,
    #[field(public, static, final)]
    TONE_AIS0: i32,
    #[field(public, static, final)]
    TONE_AIS1: i32,
    #[field(public, static, final)]
    TONE_AIS2: i32,
    #[field(public, static, final)]
    TONE_AIS3: i32,
    #[field(public, static, final)]
    TONE_C0: i32,
    #[field(public, static, final)]
    TONE_C1: i32,
    #[field(public, static, final)]
    TONE_C2: i32,
    #[field(public, static, final)]
    TONE_C3: i32,
    #[field(public, static, final)]
    TONE_C4: i32,
    #[field(public, static, final)]
    TONE_CIS0: i32,
    #[field(public, static, final)]
    TONE_CIS1: i32,
    #[field(public, static, final)]
    TONE_CIS2: i32,
    #[field(public, static, final)]
    TONE_CIS3: i32,
    #[field(public, static, final)]
    TONE_CIS4: i32,
    #[field(public, static, final)]
    TONE_D0: i32,
    #[field(public, static, final)]
    TONE_D1: i32,
    #[field(public, static, final)]
    TONE_D2: i32,
    #[field(public, static, final)]
    TONE_D3: i32,
    #[field(public, static, final)]
    TONE_D4: i32,
    #[field(public, static, final)]
    TONE_DIS0: i32,
    #[field(public, static, final)]
    TONE_DIS1: i32,
    #[field(public, static, final)]
    TONE_DIS2: i32,
    #[field(public, static, final)]
    TONE_DIS3: i32,
    #[field(public, static, final)]
    TONE_DIS4: i32,
    #[field(public, static, final)]
    TONE_E0: i32,
    #[field(public, static, final)]
    TONE_E1: i32,
    #[field(public, static, final)]
    TONE_E2: i32,
    #[field(public, static, final)]
    TONE_E3: i32,
    #[field(public, static, final)]
    TONE_E4: i32,
    #[field(public, static, final)]
    TONE_F0: i32,
    #[field(public, static, final)]
    TONE_F1: i32,
    #[field(public, static, final)]
    TONE_F2: i32,
    #[field(public, static, final)]
    TONE_F3: i32,
    #[field(public, static, final)]
    TONE_F4: i32,
    #[field(public, static, final)]
    TONE_FIS0: i32,
    #[field(public, static, final)]
    TONE_FIS1: i32,
    #[field(public, static, final)]
    TONE_FIS2: i32,
    #[field(public, static, final)]
    TONE_FIS3: i32,
    #[field(public, static, final)]
    TONE_FIS4: i32,
    #[field(public, static, final)]
    TONE_G0: i32,
    #[field(public, static, final)]
    TONE_G1: i32,
    #[field(public, static, final)]
    TONE_G2: i32,
    #[field(public, static, final)]
    TONE_G3: i32,
    #[field(public, static, final)]
    TONE_G4: i32,
    #[field(public, static, final)]
    TONE_GIS0: i32,
    #[field(public, static, final)]
    TONE_GIS1: i32,
    #[field(public, static, final)]
    TONE_GIS2: i32,
    #[field(public, static, final)]
    TONE_GIS3: i32,
    #[field(public, static, final)]
    TONE_GIS4: i32,
    #[field(public, static, final)]
    TONE_H0: i32,
    #[field(public, static, final)]
    TONE_H1: i32,
    #[field(public, static, final)]
    TONE_H2: i32,
    #[field(public, static, final)]
    TONE_H3: i32,
    #[field(public, static, final)]
    TONE_MARK: i32,
    #[field(public, static, final)]
    TONE_PAUSE: i32,
    #[field(public, static, final)]
    TONE_REPEAT: i32,
    #[field(public, static, final)]
    TONE_REPEAT_MARK: i32,
    #[field(public, static, final)]
    TONE_REPEV: i32,
    #[field(public, static, final)]
    TONE_REPEV_MARK: i32,
    #[field(public, static, final)]
    TONE_REPON: i32,
    #[field(public, static, final)]
    TONE_REPON_MARK: i32,
    #[field(public, static, final)]
    TONE_STOP: i32,
    #[field(public, static, final)]
    TONELENGTH_1_1: i32,
    #[field(public, static, final)]
    TONELENGTH_1_16: i32,
    #[field(public, static, final)]
    TONELENGTH_1_2: i32,
    #[field(public, static, final)]
    TONELENGTH_1_32: i32,
    #[field(public, static, final)]
    TONELENGTH_1_4: i32,
    #[field(public, static, final)]
    TONELENGTH_1_64: i32,
    #[field(public, static, final)]
    TONELENGTH_1_8: i32,
    #[field(public, static, final)]
    TONELENGTH_DOTTED_1_1: i32,
    #[field(public, static, final)]
    TONELENGTH_DOTTED_1_16: i32,
    #[field(public, static, final)]
    TONELENGTH_DOTTED_1_2: i32,
    #[field(public, static, final)]
    TONELENGTH_DOTTED_1_32: i32,
    #[field(public, static, final)]
    TONELENGTH_DOTTED_1_4: i32,
    #[field(public, static, final)]
    TONELENGTH_DOTTED_1_64: i32,
    #[field(public, static, final)]
    TONELENGTH_DOTTED_1_8: i32,
    #[field(private)]
    notes: ClassInstanceRef<Array<i32>>,
    #[field(private)]
    length: i32,
    #[field(private)]
    bpm: i32,
}

#[java_methods]
impl MelodyComposer {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.MelodyComposer::<clinit>()");

        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "BPM", "I", BPM).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "NO_TONE", "I", NO_TONE)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_A0", "I", 9).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_A1", "I", 21).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_A2", "I", 33).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_A3", "I", 45).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_A4", "I", TONE_A4)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_AIS0", "I", 10).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_AIS1", "I", 22).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_AIS2", "I", 34).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_AIS3", "I", 46).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_C0", "I", TONE_C0)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_C1", "I", 12).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_C2", "I", 24).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_C3", "I", 36).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_C4", "I", 48).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_CIS0", "I", 1).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_CIS1", "I", 13).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_CIS2", "I", 25).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_CIS3", "I", 37).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_CIS4", "I", 49).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_D0", "I", 2).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_D1", "I", 14).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_D2", "I", 26).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_D3", "I", 38).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_D4", "I", 50).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_DIS0", "I", 3).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_DIS1", "I", 15).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_DIS2", "I", 27).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_DIS3", "I", 39).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_DIS4", "I", 51).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_E0", "I", 4).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_E1", "I", 16).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_E2", "I", 28).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_E3", "I", 40).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_E4", "I", 52).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_F0", "I", 5).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_F1", "I", 17).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_F2", "I", 29).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_F3", "I", 41).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_F4", "I", 53).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_FIS0", "I", 6).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_FIS1", "I", 18).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_FIS2", "I", 30).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_FIS3", "I", 42).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_FIS4", "I", 54).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_G0", "I", 7).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_G1", "I", 19).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_G2", "I", 31).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_G3", "I", 43).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_G4", "I", 55).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_GIS0", "I", 8).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_GIS1", "I", 20).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_GIS2", "I", 32).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_GIS3", "I", 44).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_GIS4", "I", 56).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_H0", "I", 11).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_H1", "I", 23).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_H2", "I", 35).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_H3", "I", 47).await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_MARK", "I", TONE_MARK)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_PAUSE", "I", TONE_PAUSE)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_REPEAT", "I", TONE_REPEAT)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_REPEAT_MARK", "I", TONE_REPEAT_MARK)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_REPEV", "I", TONE_REPEV)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_REPEV_MARK", "I", TONE_REPEV_MARK)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_REPON", "I", TONE_REPON)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_REPON_MARK", "I", TONE_REPON_MARK)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONE_STOP", "I", TONE_STOP)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_1_1", "I", TONELENGTH_1_1)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_1_16", "I", 4)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_1_2", "I", 1)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_1_32", "I", 5)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_1_4", "I", 2)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_1_64", "I", 6)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_1_8", "I", 3)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_DOTTED_1_1", "I", TONELENGTH_DOTTED_1_1)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_DOTTED_1_16", "I", 11)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_DOTTED_1_2", "I", 8)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_DOTTED_1_32", "I", 12)
            .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_DOTTED_1_4", "I", 9)
            .await?;
        jvm.put_static_field(
            "com/siemens/mp/game/MelodyComposer",
            "TONELENGTH_DOTTED_1_64",
            "I",
            TONELENGTH_DOTTED_1_64,
        )
        .await?;
        jvm.put_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_DOTTED_1_8", "I", 10)
            .await?;

        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.MelodyComposer::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let notes = jvm.instantiate_array("I", (MAX_MELODY_LENGTH as usize) * 2).await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/MelodyComposer", "notes", "[I", notes)
            .await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/MelodyComposer", "bpm", "I", BPM).await
    }

    #[method(name = "setBPM", public)]
    async fn set_bpm(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, bpm: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.MelodyComposer::setBPM({this:?}, {bpm})");

        if bpm <= 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "BPM must be positive").await);
        }
        jvm.put_field(&mut this, "com/siemens/mp/game/MelodyComposer", "bpm", "I", bpm).await
    }

    #[method(public)]
    async fn append_note(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, note: i32, length: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.MelodyComposer::appendNote({this:?}, {note}, {length})");

        let valid = match note {
            TONE_C0..=NO_TONE => (TONELENGTH_1_1..=TONELENGTH_DOTTED_1_64).contains(&length),
            TONE_REPEAT | TONE_REPON | TONE_REPEAT_MARK | TONE_REPON_MARK => length >= 0,
            TONE_STOP | TONE_REPEV | TONE_MARK | TONE_REPEV_MARK => true,
            _ => false,
        };
        if !valid {
            return Err(jvm.exception("java/lang/Exception", "Invalid tone or length").await);
        }

        let count: i32 = jvm.get_field(&this, "com/siemens/mp/game/MelodyComposer", "length", "I").await?;
        if count == MAX_MELODY_LENGTH {
            return Err(jvm.exception("java/lang/Exception", "Melody is full").await);
        }

        let mut notes: ClassInstanceRef<Array<i32>> = jvm.get_field(&this, "com/siemens/mp/game/MelodyComposer", "notes", "[I").await?;
        jvm.store_array(&mut notes, (count as usize) * 2, [note, length]).await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/MelodyComposer", "length", "I", count + 1)
            .await
    }

    #[method(public)]
    async fn get_melody(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Melody>> {
        tracing::debug!("com.siemens.mp.game.MelodyComposer::getMelody({this:?})");

        let count: i32 = jvm.get_field(&this, "com/siemens/mp/game/MelodyComposer", "length", "I").await?;
        let notes: ClassInstanceRef<Array<i32>> = jvm.get_field(&this, "com/siemens/mp/game/MelodyComposer", "notes", "[I").await?;
        let bpm: i32 = jvm.get_field(&this, "com/siemens/mp/game/MelodyComposer", "bpm", "I").await?;
        let notes = jvm.load_array::<i32>(&notes, 0, (count as usize) * 2).await?;
        let mut snapshot = jvm.instantiate_array("I", notes.len()).await?;
        jvm.store_array(&mut snapshot, 0, notes).await?;

        Ok(jvm.new_class("com/siemens/mp/game/Melody", "([II)V", (snapshot, bpm)).await?.into())
    }

    #[method(public)]
    async fn reset_melody(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.MelodyComposer::resetMelody({this:?})");

        jvm.put_field(&mut this, "com/siemens/mp/game/MelodyComposer", "length", "I", 0).await
    }

    #[method(public, static)]
    async fn max_length(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.game.MelodyComposer::maxLength()");

        Ok(MAX_MELODY_LENGTH)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use alloc::{boxed::Box, sync::Arc, vec::Vec};
    use std::sync::Mutex;

    use jvm::ClassInstanceRef;

    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wie_backend::{AudioCommand, AudioEventData};
    use wie_util::Result;

    use crate::{classes::com::siemens::mp::game::Melody, get_protos};

    #[test]
    fn composed_melody_plays_a_snapshot_with_tempo_and_rests() -> Result<()> {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let platform = TestPlatform::new().with_audio_handler({
            let commands = commands.clone();
            move |command| commands.lock().unwrap().push(command)
        });

        run_jvm_test_with_system(Box::new([get_protos().into()]), Box::new(platform), move |jvm, _| async move {
            let composer = jvm.new_class("com/siemens/mp/game/MelodyComposer", "()V", ()).await?;
            let c: i32 = jvm.get_static_field("com/siemens/mp/game/MelodyComposer", "TONE_C4", "I").await?;
            let pause: i32 = jvm.get_static_field("com/siemens/mp/game/MelodyComposer", "TONE_PAUSE", "I").await?;
            let a: i32 = jvm.get_static_field("com/siemens/mp/game/MelodyComposer", "TONE_A4", "I").await?;
            let quarter: i32 = jvm.get_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_1_4", "I").await?;
            let dotted_eighth: i32 = jvm
                .get_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_DOTTED_1_8", "I")
                .await?;
            let sixty_fourth: i32 = jvm.get_static_field("com/siemens/mp/game/MelodyComposer", "TONELENGTH_1_64", "I").await?;
            let _: () = jvm
                .invoke_virtual(&composer, "com/siemens/mp/game/MelodyComposer", "setBPM", "(I)V", (120,))
                .await?;
            for (tone, length) in [(c, quarter), (pause, dotted_eighth), (a, sixty_fourth)] {
                let _: () = jvm
                    .invoke_virtual(&composer, "com/siemens/mp/game/MelodyComposer", "appendNote", "(II)V", (tone, length))
                    .await?;
            }
            let melody: ClassInstanceRef<Melody> = jvm
                .invoke_virtual(
                    &composer,
                    "com/siemens/mp/game/MelodyComposer",
                    "getMelody",
                    "()Lcom/siemens/mp/game/Melody;",
                    (),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&composer, "com/siemens/mp/game/MelodyComposer", "resetMelody", "()V", ())
                .await?;
            let _: () = jvm
                .invoke_virtual(&composer, "com/siemens/mp/game/MelodyComposer", "appendNote", "(II)V", (a, quarter))
                .await?;
            let _: () = jvm.invoke_virtual(&melody, "com/siemens/mp/game/Melody", "play", "()V", ()).await?;
            let _: () = jvm.invoke_static("com/siemens/mp/game/Melody", "stop", "()V", ()).await?;

            let commands = commands.lock().unwrap();
            let [
                AudioCommand::Play {
                    handle,
                    sequence,
                    repeat: false,
                },
                AudioCommand::Stop { handle: stopped },
            ] = &commands[..]
            else {
                panic!("expected one playback followed by stop");
            };
            assert_eq!(handle, stopped);
            assert_eq!(sequence.duration, 906);
            let notes: Vec<_> = sequence
                .events
                .iter()
                .skip(1)
                .filter_map(|event| match &event.data {
                    AudioEventData::Midi(data) => Some((event.time, data[0], data[1])),
                    _ => None,
                })
                .collect();
            assert_eq!(notes, [(0, 0x90, 60), (500, 0x80, 60), (875, 0x90, 69), (906, 0x80, 69)]);

            Ok(())
        })
    }
}
