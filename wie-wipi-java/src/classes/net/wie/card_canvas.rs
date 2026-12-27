use alloc::vec::Vec;

use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::util::Vector;

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::{
    javax::microedition::lcdui::{Canvas as MidpCanvas, Graphics as MidpGraphics},
    net::wie::MIDPKeyCode,
};

use crate::classes::org::kwis::msp::lcdui::Card;

#[repr(i32)]
#[allow(clippy::upper_case_acronyms, non_camel_case_types)]
#[derive(Copy, Clone)]
pub enum WIPIKeyCode {
    UP = -1,
    DOWN = -2,
    LEFT = -3,
    RIGHT = -4,
    FIRE = -5, // Ok
    LEFT_SOFT_KEY = -6,
    RIGHT_SOFT_KEY = -7,
    CLEAR = -16,
    CALL = -10,
    HANGUP = -11,
    VOLUME_UP = -13,
    VOLUME_DOWN = -14,

    NUM0 = 48,
    NUM1 = 49,
    NUM2 = 50,
    NUM3 = 51,
    NUM4 = 52,
    NUM5 = 53,
    NUM6 = 54,
    NUM7 = 55,
    NUM8 = 56,
    NUM9 = 57,
    HASH = 35, // #
    STAR = 42, // *
}

impl WIPIKeyCode {
    pub fn from_raw(value: i32) -> Option<Self> {
        Some(match value {
            x if x == Self::UP as i32 => Self::UP,
            x if x == Self::DOWN as i32 => Self::DOWN,
            x if x == Self::LEFT as i32 => Self::LEFT,
            x if x == Self::RIGHT as i32 => Self::RIGHT,
            x if x == Self::FIRE as i32 => Self::FIRE,
            x if x == Self::LEFT_SOFT_KEY as i32 => Self::LEFT_SOFT_KEY,
            x if x == Self::RIGHT_SOFT_KEY as i32 => Self::RIGHT_SOFT_KEY,
            x if x == Self::CLEAR as i32 => Self::CLEAR,
            x if x == Self::CALL as i32 => Self::CALL,
            x if x == Self::HANGUP as i32 => Self::HANGUP,
            x if x == Self::VOLUME_UP as i32 => Self::VOLUME_UP,
            x if x == Self::VOLUME_DOWN as i32 => Self::VOLUME_DOWN,
            x if x == Self::NUM0 as i32 => Self::NUM0,
            x if x == Self::NUM1 as i32 => Self::NUM1,
            x if x == Self::NUM2 as i32 => Self::NUM2,
            x if x == Self::NUM3 as i32 => Self::NUM3,
            x if x == Self::NUM4 as i32 => Self::NUM4,
            x if x == Self::NUM5 as i32 => Self::NUM5,
            x if x == Self::NUM6 as i32 => Self::NUM6,
            x if x == Self::NUM7 as i32 => Self::NUM7,
            x if x == Self::NUM8 as i32 => Self::NUM8,
            x if x == Self::NUM9 as i32 => Self::NUM9,
            x if x == Self::HASH as i32 => Self::HASH,
            x if x == Self::STAR as i32 => Self::STAR,
            _ => return None,
        })
    }

    pub fn from_midp_raw(keycode: i32) -> i32 {
        match MIDPKeyCode::from_raw(keycode) {
            Some(MIDPKeyCode::UP) => Self::UP as i32,
            Some(MIDPKeyCode::DOWN) => Self::DOWN as i32,
            Some(MIDPKeyCode::LEFT) => Self::LEFT as i32,
            Some(MIDPKeyCode::RIGHT) => Self::RIGHT as i32,
            Some(MIDPKeyCode::FIRE) => Self::FIRE as i32,
            Some(MIDPKeyCode::LEFT_SOFT_KEY) => Self::LEFT_SOFT_KEY as i32,
            Some(MIDPKeyCode::RIGHT_SOFT_KEY) => Self::RIGHT_SOFT_KEY as i32,
            Some(MIDPKeyCode::CLEAR) => Self::CLEAR as i32,
            Some(MIDPKeyCode::CALL) => Self::CALL as i32,
            Some(MIDPKeyCode::HANGUP) => Self::HANGUP as i32,
            Some(MIDPKeyCode::VOLUME_UP) => Self::VOLUME_UP as i32,
            Some(MIDPKeyCode::VOLUME_DOWN) => Self::VOLUME_DOWN as i32,
            Some(MIDPKeyCode::KEY_NUM0) => Self::NUM0 as i32,
            Some(MIDPKeyCode::KEY_NUM1) => Self::NUM1 as i32,
            Some(MIDPKeyCode::KEY_NUM2) => Self::NUM2 as i32,
            Some(MIDPKeyCode::KEY_NUM3) => Self::NUM3 as i32,
            Some(MIDPKeyCode::KEY_NUM4) => Self::NUM4 as i32,
            Some(MIDPKeyCode::KEY_NUM5) => Self::NUM5 as i32,
            Some(MIDPKeyCode::KEY_NUM6) => Self::NUM6 as i32,
            Some(MIDPKeyCode::KEY_NUM7) => Self::NUM7 as i32,
            Some(MIDPKeyCode::KEY_NUM8) => Self::NUM8 as i32,
            Some(MIDPKeyCode::KEY_NUM9) => Self::NUM9 as i32,
            Some(MIDPKeyCode::KEY_POUND) => Self::HASH as i32,
            Some(MIDPKeyCode::KEY_STAR) => Self::STAR as i32,
            None => keycode,
        }
    }
}

// class net.wie.CardCanvas
#[java_class(name = "net/wie/CardCanvas", extends = "javax/microedition/lcdui/Canvas", public)]
pub struct CardCanvas {
    #[field(private)]
    cards: ClassInstanceRef<Vector>,
    #[field(private)]
    dockedCard: ClassInstanceRef<Card>,
}

#[java_methods]
impl CardCanvas {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("net.wie.CardCanvas::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/lcdui/Canvas", "<init>", "()V", ()).await?;

        let _: () = jvm
            .invoke_virtual(&this, "javax/microedition/lcdui/Canvas", "setFullScreenMode", "(Z)V", (true,))
            .await?;

        let cards = jvm.new_class("java/util/Vector", "()V", ()).await?;
        jvm.put_field(&this, "net/wie/CardCanvas", "cards", "Ljava/util/Vector;", cards).await?;

        Ok(())
    }

    #[method(protected)]
    async fn paint(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, g: ClassInstanceRef<MidpGraphics>) -> JvmResult<()> {
        tracing::debug!("net.wie.CardCanvas::paint({this:?}, {g:?})");

        MidpGraphics::with_paint_clip(jvm, g.clone(), Self::paint_cards(jvm, this, g)).await
    }

    async fn paint_cards(jvm: &Jvm, this: ClassInstanceRef<Self>, g: ClassInstanceRef<MidpGraphics>) -> JvmResult<()> {
        let mut paint_geometry = [0; 6];
        for (value, method) in
            paint_geometry
                .iter_mut()
                .zip(["getTranslateX", "getTranslateY", "getClipX", "getClipY", "getClipWidth", "getClipHeight"])
        {
            *value = jvm.invoke_virtual(&g, "javax/microedition/lcdui/Graphics", method, "()I", ()).await?;
        }
        let [translate_x, translate_y, clip_x, clip_y, clip_width, clip_height] = paint_geometry;
        let graphics = jvm
            .new_class("org/kwis/msp/lcdui/Graphics", "(Ljavax/microedition/lcdui/Graphics;)V", (g,))
            .await?;

        let cards: ClassInstanceRef<Vector> = jvm.get_field(&this, "net/wie/CardCanvas", "cards", "Ljava/util/Vector;").await?;
        let length = jvm.invoke_virtual(&cards, "java/util/Vector", "size", "()I", ()).await?;

        // Stacked cards are laid out in the area below the docked card, which is drawn above them.
        let area_top = Self::card_area_top(jvm, &this, None).await?;
        let mut layers = Vec::new();
        for i in 0..length {
            let card: ClassInstanceRef<Card> = jvm
                .invoke_virtual(&cards, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (i,))
                .await?;
            layers.push((card, area_top));
        }
        let docked_card: ClassInstanceRef<Card> = jvm
            .get_field(&this, "net/wie/CardCanvas", "dockedCard", "Lorg/kwis/msp/lcdui/Card;")
            .await?;
        if !docked_card.is_null() {
            layers.push((docked_card, 0));
        }

        // The docked card always paints the clip above the card area, so coverage is tested on the rest of the clip.
        let covered_top = clip_y.max(area_top);
        let mut visible_cards = Vec::new();
        for (card, top) in layers {
            let x: i32 = jvm.invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "getX", "()I", ()).await?;
            let y: i32 = jvm.invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "getY", "()I", ()).await?;
            let y = top + y;
            let width: i32 = jvm.invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "getWidth", "()I", ()).await?;
            let height: i32 = jvm.invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "getHeight", "()I", ()).await?;
            let transparent: bool = jvm.get_field(&card, "org/kwis/msp/lcdui/Card", "transparent", "Z").await?;

            // Only a transparent card is drawn over the card below it, so an opaque card covering the whole clip hides every lower card.
            if !transparent && x <= clip_x && y <= covered_top && x + width >= clip_x + clip_width && y + height >= clip_y + clip_height {
                visible_cards.clear();
            }
            visible_cards.push((card, x, y, width, height));
        }

        for (card, x, y, width, height) in visible_cards {
            let _: () = jvm.invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "reset", "()V", ()).await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "translate",
                    "(II)V",
                    (translate_x + x, translate_y + y),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "setClip",
                    "(IIII)V",
                    (clip_x - x, clip_y - y, clip_width, clip_height),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "clipRect", "(IIII)V", (0, 0, width, height))
                .await?;

            let paint_result: JvmResult<()> = jvm
                .invoke_virtual(
                    &card,
                    "org/kwis/msp/lcdui/Card",
                    "paint",
                    "(Lorg/kwis/msp/lcdui/Graphics;)V",
                    (graphics.clone(),),
                )
                .await;
            let reset_result: JvmResult<()> = jvm.invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "reset", "()V", ()).await;
            paint_result?;
            reset_result?;
        }

        Ok(())
    }

    #[method(protected)]
    async fn key_pressed(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, key_code: i32) -> JvmResult<()> {
        tracing::debug!("net.wie.CardCanvas::keyPressed({this:?}, {key_code})");

        let key_code = WIPIKeyCode::from_midp_raw(key_code);

        let cards: ClassInstanceRef<Vector> = jvm.get_field(&this, "net/wie/CardCanvas", "cards", "Ljava/util/Vector;").await?;
        let length = jvm.invoke_virtual(&cards, "java/util/Vector", "size", "()I", ()).await?;

        for i in (0..length).rev() {
            let card: ClassInstanceRef<Card> = jvm
                .invoke_virtual(&cards, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (i,))
                .await?;
            let propagate: bool = jvm
                .invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "keyNotify", "(II)Z", (1i32, key_code))
                .await?;

            if !propagate {
                break;
            }
        }

        Ok(())
    }

    #[method(protected)]
    async fn key_repeated(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, key_code: i32) -> JvmResult<()> {
        tracing::debug!("net.wie.CardCanvas::keyRepeated({this:?}, {key_code})");

        let key_code = WIPIKeyCode::from_midp_raw(key_code);

        let cards: ClassInstanceRef<Vector> = jvm.get_field(&this, "net/wie/CardCanvas", "cards", "Ljava/util/Vector;").await?;
        let length = jvm.invoke_virtual(&cards, "java/util/Vector", "size", "()I", ()).await?;

        for i in (0..length).rev() {
            let card: ClassInstanceRef<Card> = jvm
                .invoke_virtual(&cards, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (i,))
                .await?;
            let propagate: bool = jvm
                .invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "keyNotify", "(II)Z", (3i32, key_code))
                .await?;

            if !propagate {
                break;
            }
        }

        Ok(())
    }

    #[method(protected)]
    async fn key_released(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, key_code: i32) -> JvmResult<()> {
        tracing::debug!("net.wie.CardCanvas::keyReleased({this:?}, {key_code})");

        let key_code = WIPIKeyCode::from_midp_raw(key_code);

        let cards: ClassInstanceRef<Vector> = jvm.get_field(&this, "net/wie/CardCanvas", "cards", "Ljava/util/Vector;").await?;
        let length = jvm.invoke_virtual(&cards, "java/util/Vector", "size", "()I", ()).await?;

        for i in (0..length).rev() {
            let card: ClassInstanceRef<Card> = jvm
                .invoke_virtual(&cards, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (i,))
                .await?;
            let propagate: bool = jvm
                .invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "keyNotify", "(II)Z", (2i32, key_code))
                .await?;

            if !propagate {
                break;
            }
        }

        Ok(())
    }

    #[method(public)]
    async fn push_card(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, c: ClassInstanceRef<Card>) -> JvmResult<()> {
        tracing::debug!("net.wie.CardCanvas::pushCard({this:?}, {c:?})");

        if c.is_null() {
            return Ok(());
        }

        let cards: ClassInstanceRef<Vector> = jvm.get_field(&this, "net/wie/CardCanvas", "cards", "Ljava/util/Vector;").await?;
        let canvas: ClassInstanceRef<MidpCanvas> = jvm
            .get_field(&c, "org/kwis/msp/lcdui/Card", "canvas", "Ljavax/microedition/lcdui/Canvas;")
            .await?;
        let index: i32 = jvm
            .invoke_virtual(&cards, "java/util/Vector", "indexOf", "(Ljava/lang/Object;)I", (c.clone(),))
            .await?;
        if !canvas.is_null() || index >= 0 {
            return Ok(());
        }

        let _: () = jvm
            .invoke_virtual(&cards, "java/util/Vector", "addElement", "(Ljava/lang/Object;)V", (c.clone(),))
            .await?;

        let _: () = jvm
            .invoke_virtual(
                &c,
                "org/kwis/msp/lcdui/Card",
                "setCanvas",
                "(Ljavax/microedition/lcdui/Canvas;)V",
                (this.clone(),),
            )
            .await?;

        let _: () = jvm.invoke_virtual(&this, "javax/microedition/lcdui/Canvas", "repaint", "()V", ()).await?;

        Ok(())
    }

    #[method(public)]
    async fn pop_card(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Card>> {
        tracing::debug!("net.wie.CardCanvas::popCard({this:?})");

        let cards: ClassInstanceRef<Vector> = jvm.get_field(&this, "net/wie/CardCanvas", "cards", "Ljava/util/Vector;").await?;
        let length: i32 = jvm.invoke_virtual(&cards, "java/util/Vector", "size", "()I", ()).await?;
        if length == 0 {
            return Ok(None.into());
        }

        let card: ClassInstanceRef<Card> = jvm
            .invoke_virtual(&cards, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (length - 1,))
            .await?;

        let _: () = jvm
            .invoke_virtual(
                &card,
                "org/kwis/msp/lcdui/Card",
                "setCanvas",
                "(Ljavax/microedition/lcdui/Canvas;)V",
                (None,),
            )
            .await?;
        let _: ClassInstanceRef<Card> = jvm
            .invoke_virtual(&cards, "java/util/Vector", "remove", "(I)Ljava/lang/Object;", (length - 1,))
            .await?;
        let _: () = jvm.invoke_virtual(&this, "javax/microedition/lcdui/Canvas", "repaint", "()V", ()).await?;

        Ok(card)
    }

    #[method(public)]
    async fn remove_card(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, card: ClassInstanceRef<Card>) -> JvmResult<bool> {
        tracing::debug!("net.wie.CardCanvas::removeCard({this:?}, {card:?})");

        if card.is_null() {
            return Ok(false);
        }

        let cards: ClassInstanceRef<Vector> = jvm.get_field(&this, "net/wie/CardCanvas", "cards", "Ljava/util/Vector;").await?;
        let index: i32 = jvm
            .invoke_virtual(&cards, "java/util/Vector", "indexOf", "(Ljava/lang/Object;)I", (card.clone(),))
            .await?;
        if index < 0 {
            return Ok(false);
        }

        let _: () = jvm
            .invoke_virtual(
                &card,
                "org/kwis/msp/lcdui/Card",
                "setCanvas",
                "(Ljavax/microedition/lcdui/Canvas;)V",
                (None,),
            )
            .await?;
        let _: bool = jvm
            .invoke_virtual(&cards, "java/util/Vector", "removeElement", "(Ljava/lang/Object;)Z", (card.clone(),))
            .await?;
        let _: () = jvm.invoke_virtual(&this, "javax/microedition/lcdui/Canvas", "repaint", "()V", ()).await?;

        Ok(true)
    }

    pub async fn card_area_top(jvm: &Jvm, this: &ClassInstanceRef<Self>, card: Option<&ClassInstanceRef<Card>>) -> JvmResult<i32> {
        let docked_card: ClassInstanceRef<Card> = jvm
            .get_field(this, "net/wie/CardCanvas", "dockedCard", "Lorg/kwis/msp/lcdui/Card;")
            .await?;
        if docked_card.is_null() {
            return Ok(0);
        }
        if let Some(card) = card
            && docked_card.equals(&***card)?
        {
            return Ok(0);
        }

        // Only a card docked at the top of the screen, like the annunciator strip, pushes the card area down.
        let y: i32 = jvm.invoke_virtual(&docked_card, "org/kwis/msp/lcdui/Card", "getY", "()I", ()).await?;
        if y != 0 {
            return Ok(0);
        }

        jvm.invoke_virtual(&docked_card, "org/kwis/msp/lcdui/Card", "getHeight", "()I", ()).await
    }

    #[method(public)]
    async fn get_docked_card(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Card>> {
        tracing::debug!("net.wie.CardCanvas::getDockedCard({this:?})");

        jvm.get_field(&this, "net/wie/CardCanvas", "dockedCard", "Lorg/kwis/msp/lcdui/Card;")
            .await
    }

    #[method(public)]
    async fn set_docked_card(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, card: ClassInstanceRef<Card>) -> JvmResult<()> {
        tracing::debug!("net.wie.CardCanvas::setDockedCard({this:?}, {card:?})");

        let previous: ClassInstanceRef<Card> = jvm
            .get_field(&this, "net/wie/CardCanvas", "dockedCard", "Lorg/kwis/msp/lcdui/Card;")
            .await?;
        if !card.is_null() && !previous.is_null() && previous.equals(&**card)? {
            return Ok(());
        }
        if !previous.is_null() {
            let _: () = jvm
                .invoke_virtual(
                    &previous,
                    "org/kwis/msp/lcdui/Card",
                    "setCanvas",
                    "(Ljavax/microedition/lcdui/Canvas;)V",
                    (None,),
                )
                .await?;
        }
        jvm.put_field(&this, "net/wie/CardCanvas", "dockedCard", "Lorg/kwis/msp/lcdui/Card;", card.clone())
            .await?;
        if !card.is_null() {
            let _: () = jvm
                .invoke_virtual(
                    &card,
                    "org/kwis/msp/lcdui/Card",
                    "setCanvas",
                    "(Ljavax/microedition/lcdui/Canvas;)V",
                    (this.clone(),),
                )
                .await?;
        }
        jvm.invoke_virtual(&this, "javax/microedition/lcdui/Canvas", "repaint", "()V", ()).await
    }

    #[method(public)]
    async fn count_card(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("net.wie.CardCanvas::countCard({this:?})");

        let cards: ClassInstanceRef<Vector> = jvm.get_field(&this, "net/wie/CardCanvas", "cards", "Ljava/util/Vector;").await?;
        jvm.invoke_virtual(&cards, "java/util/Vector", "size", "()I", ()).await
    }

    #[method(public)]
    async fn remove_all_cards(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("net.wie.CardCanvas::removeAllCards");

        let cards: ClassInstanceRef<Vector> = jvm.get_field(&this, "net/wie/CardCanvas", "cards", "Ljava/util/Vector;").await?;
        let length = jvm.invoke_virtual(&cards, "java/util/Vector", "size", "()I", ()).await?;

        // Hiding a card may remove the cards it owns above it, so go from the top down.
        for i in (0..length).rev() {
            let card: ClassInstanceRef<Card> = jvm
                .invoke_virtual(&cards, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (i,))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &card,
                    "org/kwis/msp/lcdui/Card",
                    "setCanvas",
                    "(Ljavax/microedition/lcdui/Canvas;)V",
                    (None,),
                )
                .await?;
        }

        let _: () = jvm.invoke_virtual(&cards, "java/util/Vector", "removeAllElements", "()V", ()).await?;
        if length != 0 {
            let _: () = jvm.invoke_virtual(&this, "javax/microedition/lcdui/Canvas", "repaint", "()V", ()).await?;
        }

        Ok(())
    }

    // wie private
    #[method(protected)]
    async fn handle_notify_event(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        r#type: i32,
        param1: i32,
        param2: i32,
    ) -> JvmResult<()> {
        tracing::debug!("net.wie.CardCanvas::handleNotifyEvent({this:?}, {type}, {param1}, {param2})");

        let cards: ClassInstanceRef<Vector> = jvm.get_field(&this, "net/wie/CardCanvas", "cards", "Ljava/util/Vector;").await?;
        let length: i32 = jvm.invoke_virtual(&cards, "java/util/Vector", "size", "()I", ()).await?;
        if length == 0 {
            return Ok(());
        }
        let top_card: ClassInstanceRef<Card> = jvm
            .invoke_virtual(&cards, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (length - 1,))
            .await?;

        let _: () = jvm
            .invoke_virtual(&top_card, "org/kwis/msp/lcdui/Card", "notifyEvent", "(III)V", (r#type, param1, param2))
            .await?;

        Ok(())
    }
}
