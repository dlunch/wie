use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};

use test_utils::run_jvm_test;
use wie_m3g::classes::javax::microedition::m3g::{AnimationController, AnimationTrack, KeyframeSequence};
use wie_util::Result;

async fn track(
    jvm: &Jvm,
    mode: i32,
    property: i32,
    start: &[f32],
    end: &[f32],
) -> JvmResult<(ClassInstanceRef<AnimationTrack>, ClassInstanceRef<AnimationController>)> {
    let sequence = jvm
        .new_class("javax/microedition/m3g/KeyframeSequence", "(III)V", (2, start.len() as i32, mode))
        .await?;
    let _: () = jvm
        .invoke_virtual(&sequence, "javax/microedition/m3g/KeyframeSequence", "setDuration", "(I)V", (100,))
        .await?;
    let value = jvm.instantiate_array("F", start.len()).await?;
    for (i, data) in [(0, start), (1, end)] {
        jvm.store_array(&value, 0, data.iter().copied()).await?;
        let _: () = jvm
            .invoke_virtual(
                &sequence,
                "javax/microedition/m3g/KeyframeSequence",
                "setKeyframe",
                "(II[F)V",
                (i, i * 100, value.clone()),
            )
            .await?;
    }
    let track = jvm
        .new_class(
            "javax/microedition/m3g/AnimationTrack",
            "(Ljavax/microedition/m3g/KeyframeSequence;I)V",
            (sequence, property),
        )
        .await?;
    let controller = jvm.new_class("javax/microedition/m3g/AnimationController", "()V", ()).await?;
    let _: () = jvm
        .invoke_virtual(
            &track,
            "javax/microedition/m3g/AnimationTrack",
            "setController",
            "(Ljavax/microedition/m3g/AnimationController;)V",
            (controller.clone(),),
        )
        .await?;
    Ok((track.into(), controller.into()))
}

#[test]
fn controller_blends_tracks_and_preserves_position_on_reversal() -> Result<()> {
    run_jvm_test(Box::new([wie_m3g::get_protos().into()]), |jvm| async move {
        let light = jvm.new_class("javax/microedition/m3g/Light", "()V", ()).await?;
        let (step, controller) = track(&jvm, KeyframeSequence::STEP, AnimationTrack::INTENSITY, &[2.0], &[3.0]).await?;
        let (spline, playback) = track(&jvm, KeyframeSequence::SPLINE, AnimationTrack::INTENSITY, &[0.0], &[8.0]).await?;
        let _: () = jvm
            .invoke_virtual(&controller, "javax/microedition/m3g/AnimationController", "setWeight", "(F)V", (0.25f32,))
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &controller,
                "javax/microedition/m3g/AnimationController",
                "setActiveInterval",
                "(II)V",
                (25, 50),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &playback,
                "javax/microedition/m3g/AnimationController",
                "setSpeed",
                "(FI)V",
                (-1.0f32, 50),
            )
            .await?;
        for item in [step, spline] {
            let _: () = jvm
                .invoke_virtual(
                    &light,
                    "javax/microedition/m3g/Object3D",
                    "addAnimationTrack",
                    "(Ljavax/microedition/m3g/AnimationTrack;)V",
                    (item,),
                )
                .await?;
        }
        // With speed -1 around time 50, the spline is at 75, 50, 25. The step contributes 0.5 only at world time 25.
        for (time, expected) in [(25, 7.25), (50, 4.0), (75, 1.25)] {
            let _: i32 = jvm
                .invoke_virtual(&light, "javax/microedition/m3g/Object3D", "animate", "(I)I", (time,))
                .await?;
            let intensity: f32 = jvm
                .invoke_virtual(&light, "javax/microedition/m3g/Light", "getIntensity", "()F", ())
                .await?;
            assert_eq!(intensity, expected);
        }
        Ok(())
    })
}

#[test]
fn spherical_interpolation_respects_quaternion_sign_and_endpoint_tangents() -> Result<()> {
    run_jvm_test(Box::new([wie_m3g::get_protos().into()]), |jvm| async move {
        for (mode, w, expected) in [(KeyframeSequence::SLERP, -1.0, 67.5), (KeyframeSequence::SQUAD, 1.0, 14.0625)] {
            let group = jvm.new_class("javax/microedition/m3g/Group", "()V", ()).await?;
            let (track, _) = track(&jvm, mode, AnimationTrack::ORIENTATION, &[0.0, 0.0, 0.0, 1.0], &[0.0, 0.0, 1.0, w]).await?;
            let _: () = jvm
                .invoke_virtual(
                    &group,
                    "javax/microedition/m3g/Object3D",
                    "addAnimationTrack",
                    "(Ljavax/microedition/m3g/AnimationTrack;)V",
                    (track,),
                )
                .await?;
            let _: i32 = jvm
                .invoke_virtual(&group, "javax/microedition/m3g/Object3D", "animate", "(I)I", (25,))
                .await?;
            let output = jvm.instantiate_array("F", 4).await?;
            let _: () = jvm
                .invoke_virtual(
                    &group,
                    "javax/microedition/m3g/Transformable",
                    "getOrientation",
                    "([F)V",
                    (output.clone(),),
                )
                .await?;
            let rotation: Vec<f32> = jvm.load_array(&output, 0, 4).await?;
            assert!((rotation[0] - expected).abs() < 0.001 && rotation[3] > 0.99, "{rotation:?}");
        }
        Ok(())
    })
}
