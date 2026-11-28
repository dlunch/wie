use alloc::{vec, vec::Vec};

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::{lcdui::Graphics, lwc::Component};

// class org.kwis.msp.lwc.ContainerComponent
#[java_class(name = "org/kwis/msp/lwc/ContainerComponent", extends = "org/kwis/msp/lwc/Component", public, abstract)]
pub struct ContainerComponent {
    #[field(protected)]
    cmps: ClassInstanceRef<Array<Component>>,
    #[field(protected)]
    ncomp: i32,
    #[field(protected)]
    cmpFocus: ClassInstanceRef<Component>,
    #[field(protected)]
    offsetX: i32,
    #[field(protected)]
    offsetY: i32,
    #[field(protected)]
    insetLeft: i16,
    #[field(protected)]
    insetRight: i16,
    #[field(protected)]
    insetTop: i16,
    #[field(protected)]
    insetBottom: i16,
    #[field(protected)]
    useFrame: bool,
}

#[java_methods]
impl ContainerComponent {
    #[method(constructor, protected)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::<init>({this:?})");
        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;
        let array = jvm.instantiate_array("Lorg/kwis/msp/lwc/Component;", 0).await?;
        jvm.put_field(
            &mut this,
            "org/kwis/msp/lwc/ContainerComponent",
            "cmps",
            "[Lorg/kwis/msp/lwc/Component;",
            array,
        )
        .await
    }

    pub async fn children<T: Sync>(jvm: &Jvm, this: &ClassInstanceRef<T>) -> JvmResult<Vec<ClassInstanceRef<Component>>> {
        let array: ClassInstanceRef<Array<Component>> = jvm
            .get_field(this, "org/kwis/msp/lwc/ContainerComponent", "cmps", "[Lorg/kwis/msp/lwc/Component;")
            .await?;
        let count: i32 = jvm.get_field(this, "org/kwis/msp/lwc/ContainerComponent", "ncomp", "I").await?;
        jvm.load_array(&array, 0, count as usize).await
    }

    pub async fn notify_visibility(jvm: &Jvm, component: ClassInstanceRef<Component>, show: bool) -> JvmResult<()> {
        let mut pending = vec![(component, Some(show))];
        while let Some((mut component, requested)) = pending.pop() {
            let shown = if let Some(show) = requested {
                show
            } else {
                // A previous callback may have removed or reparented a sibling.
                let parent: ClassInstanceRef<Self> = jvm
                    .get_field(
                        &component,
                        "org/kwis/msp/lwc/Component",
                        "parent",
                        "Lorg/kwis/msp/lwc/ContainerComponent;",
                    )
                    .await?;
                !parent.is_null() && jvm.get_field::<bool>(&parent, "org/kwis/msp/lwc/Component", "shown", "Z").await?
            };
            if jvm.get_field::<bool>(&component, "org/kwis/msp/lwc/Component", "shown", "Z").await? == shown {
                continue;
            }
            jvm.put_field(&mut component, "org/kwis/msp/lwc/Component", "shown", "Z", shown).await?;
            let _: bool = jvm
                .invoke_virtual(
                    &component,
                    "org/kwis/msp/lwc/Component",
                    "processEvent",
                    "(IIII)Z",
                    (2, i32::from(shown), 0, 0),
                )
                .await?;
            if jvm.is_instance(&**component, "org/kwis/msp/lwc/ContainerComponent") {
                pending.extend(Self::children(jvm, &component).await?.into_iter().rev().map(|child| (child, None)));
            }
        }
        Ok(())
    }

    async fn store_children(jvm: &Jvm, this: &mut ClassInstanceRef<Self>, children: Vec<ClassInstanceRef<Component>>) -> JvmResult<()> {
        let count = children.len();
        let mut array = jvm.instantiate_array("Lorg/kwis/msp/lwc/Component;", count).await?;
        jvm.store_array(&mut array, 0, children).await?;
        jvm.put_field(
            this,
            "org/kwis/msp/lwc/ContainerComponent",
            "cmps",
            "[Lorg/kwis/msp/lwc/Component;",
            array,
        )
        .await?;
        jvm.put_field(this, "org/kwis/msp/lwc/ContainerComponent", "ncomp", "I", count as i32)
            .await
    }

    #[method(public)]
    async fn get_number_of_component(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::getNumberOfComponent({this:?})");
        jvm.get_field(&this, "org/kwis/msp/lwc/ContainerComponent", "ncomp", "I").await
    }

    #[method(public)]
    async fn get_component(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, index: i32) -> JvmResult<ClassInstanceRef<Component>> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::getComponent({this:?}, {index})");
        let count: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ContainerComponent", "ncomp", "I").await?;
        if index < 0 || index >= count {
            return Ok(None.into());
        }
        let array: ClassInstanceRef<Array<Component>> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ContainerComponent", "cmps", "[Lorg/kwis/msp/lwc/Component;")
            .await?;
        Ok(jvm.load_array(&array, index as usize, 1).await?.remove(0))
    }

    async fn check_new_child(jvm: &Jvm, component: &ClassInstanceRef<Component>) -> JvmResult<()> {
        if component.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "null child").await);
        }
        let parent: ClassInstanceRef<Self> = jvm
            .get_field(component, "org/kwis/msp/lwc/Component", "parent", "Lorg/kwis/msp/lwc/ContainerComponent;")
            .await?;
        if !parent.is_null() {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "child already has a parent").await);
        }
        Ok(())
    }

    #[method(public)]
    async fn add_component(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, component: ClassInstanceRef<Component>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::addComponent({this:?}, {component:?})");
        let index: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ContainerComponent", "ncomp", "I").await?;
        let _: () = jvm
            .invoke_virtual(
                &this,
                "org/kwis/msp/lwc/ContainerComponent",
                "addComponent",
                "(ILorg/kwis/msp/lwc/Component;)V",
                (index, component),
            )
            .await?;
        Ok(index)
    }

    #[method(name = "addComponent", public)]
    async fn add_component_index(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        index: i32,
        mut component: ClassInstanceRef<Component>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::addComponent({this:?}, {index}, {component:?})");
        Self::check_new_child(jvm, &component).await?;
        let mut children = Self::children(jvm, &this).await?;
        if index < 0 || index as usize > children.len() {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "invalid child index").await);
        }
        children.insert(index as usize, component.clone());
        Self::store_children(jvm, &mut this, children).await?;
        jvm.put_field(
            &mut component,
            "org/kwis/msp/lwc/Component",
            "parent",
            "Lorg/kwis/msp/lwc/ContainerComponent;",
            this.clone(),
        )
        .await?;
        let focus: ClassInstanceRef<Component> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ContainerComponent", "cmpFocus", "Lorg/kwis/msp/lwc/Component;")
            .await?;
        if focus.is_null()
            && jvm
                .invoke_virtual::<_, bool>(&component, "org/kwis/msp/lwc/Component", "canHandleInput", "()Z", ())
                .await?
        {
            let _: () = jvm
                .invoke_virtual(&component, "org/kwis/msp/lwc/Component", "setFocus", "()V", ())
                .await?;
        }
        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "invalidate", "()V", ()).await?;
        if jvm.get_field::<bool>(&this, "org/kwis/msp/lwc/Component", "shown", "Z").await? {
            Self::notify_visibility(jvm, component, true).await?;
        }
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await
    }

    #[method(public)]
    async fn set_component(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
        component: ClassInstanceRef<Component>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::setComponent({this:?}, {index}, {component:?})");
        Self::check_new_child(jvm, &component).await?;
        let _: () = jvm
            .invoke_virtual(&this, "org/kwis/msp/lwc/ContainerComponent", "removeComponent", "(I)V", (index,))
            .await?;
        jvm.invoke_virtual(
            &this,
            "org/kwis/msp/lwc/ContainerComponent",
            "addComponent",
            "(ILorg/kwis/msp/lwc/Component;)V",
            (index, component),
        )
        .await
    }

    #[method(public)]
    async fn remove_all_components(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::removeAllComponents({this:?})");
        for child in Self::children(jvm, &this).await?.into_iter().rev() {
            let _: () = jvm
                .invoke_virtual(
                    &this,
                    "org/kwis/msp/lwc/ContainerComponent",
                    "removeComponent",
                    "(Lorg/kwis/msp/lwc/Component;)V",
                    (child,),
                )
                .await?;
        }
        Ok(())
    }

    #[method(public)]
    async fn get_index_of(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, component: ClassInstanceRef<Component>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::getIndexOf({this:?}, {component:?})");
        if !component.is_null() {
            for (index, child) in Self::children(jvm, &this).await?.into_iter().enumerate() {
                if child.equals(&**component)? {
                    return Ok(index as i32);
                }
            }
        }
        Ok(-1)
    }

    #[method(name = "removeComponent", public)]
    async fn remove_component_index(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, index: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::removeComponent({this:?}, {index})");
        let mut children = Self::children(jvm, &this).await?;
        if index < 0 || index as usize >= children.len() {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "invalid child index").await);
        }
        let mut removed = children.remove(index as usize);
        Self::store_children(jvm, &mut this, children).await?;
        jvm.put_field(
            &mut removed,
            "org/kwis/msp/lwc/Component",
            "parent",
            "Lorg/kwis/msp/lwc/ContainerComponent;",
            ClassInstanceRef::<Self>::from(None),
        )
        .await?;
        let focus: ClassInstanceRef<Component> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ContainerComponent", "cmpFocus", "Lorg/kwis/msp/lwc/Component;")
            .await?;
        if !focus.is_null() && focus.equals(&**removed)? {
            jvm.put_field(
                &mut this,
                "org/kwis/msp/lwc/ContainerComponent",
                "cmpFocus",
                "Lorg/kwis/msp/lwc/Component;",
                ClassInstanceRef::<Component>::from(None),
            )
            .await?;
            let _: bool = jvm
                .invoke_virtual(&removed, "org/kwis/msp/lwc/Component", "processEvent", "(IIII)Z", (1, 0, 0, 0))
                .await?;
        }
        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "invalidate", "()V", ()).await?;
        Self::notify_visibility(jvm, removed, false).await?;
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await
    }

    #[method(public)]
    async fn remove_component(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        component: ClassInstanceRef<Component>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::removeComponent({this:?}, {component:?})");
        let index: i32 = jvm
            .invoke_virtual(
                &this,
                "org/kwis/msp/lwc/ContainerComponent",
                "getIndexOf",
                "(Lorg/kwis/msp/lwc/Component;)I",
                (component,),
            )
            .await?;
        if index >= 0 {
            let _: () = jvm
                .invoke_virtual(&this, "org/kwis/msp/lwc/ContainerComponent", "removeComponent", "(I)V", (index,))
                .await?;
        }
        Ok(())
    }

    async fn traversal_component(jvm: &Jvm, this: ClassInstanceRef<Self>, backwards: bool) -> JvmResult<ClassInstanceRef<Component>> {
        let mut children = Self::children(jvm, &this).await?;
        if backwards {
            children.reverse();
        }
        let focus: ClassInstanceRef<Component> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ContainerComponent", "cmpFocus", "Lorg/kwis/msp/lwc/Component;")
            .await?;
        let mut past_focus = focus.is_null();
        for child in children {
            if !past_focus {
                past_focus = child.equals(&**focus)?;
            } else if jvm
                .invoke_virtual::<_, bool>(&child, "org/kwis/msp/lwc/Component", "canHandleInput", "()Z", ())
                .await?
            {
                return Ok(child);
            }
        }
        Ok(None.into())
    }

    #[method(protected)]
    async fn get_next_traversal_component(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Component>> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::getNextTraversalComponent({this:?})");
        Self::traversal_component(jvm, this, false).await
    }

    #[method(protected)]
    async fn get_prev_traversal_component(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Component>> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::getPrevTraversalComponent({this:?})");
        Self::traversal_component(jvm, this, true).await
    }

    #[method(public)]
    async fn can_handle_input(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::canHandleInput({this:?})");
        let focus: ClassInstanceRef<Component> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ContainerComponent", "cmpFocus", "Lorg/kwis/msp/lwc/Component;")
            .await?;
        Ok(!focus.is_null())
    }

    #[method(public)]
    async fn focus_notify(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, focused: bool) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::focusNotify({this:?}, {focused})");
        let _: () = jvm
            .invoke_special(&this, "org/kwis/msp/lwc/Component", "focusNotify", "(Z)V", (focused,))
            .await?;
        let focus: ClassInstanceRef<Component> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ContainerComponent", "cmpFocus", "Lorg/kwis/msp/lwc/Component;")
            .await?;
        if !focus.is_null()
            && jvm
                .invoke_virtual::<_, bool>(&focus, "org/kwis/msp/lwc/Component", "hasFocus", "()Z", ())
                .await?
                != focused
        {
            let _: bool = jvm
                .invoke_virtual(
                    &focus,
                    "org/kwis/msp/lwc/Component",
                    "processEvent",
                    "(IIII)Z",
                    (1, i32::from(focused), 0, 0),
                )
                .await?;
        }
        Ok(())
    }

    #[method(protected)]
    async fn key_notify(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, event_type: i32, key: i32) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::keyNotify({this:?}, {event_type}, {key})");
        let focus: ClassInstanceRef<Component> = jvm
            .get_field(&this, "org/kwis/msp/lwc/ContainerComponent", "cmpFocus", "Lorg/kwis/msp/lwc/Component;")
            .await?;
        if focus.is_null() {
            return Ok(false);
        }
        jvm.invoke_virtual(&focus, "org/kwis/msp/lwc/Component", "processEvent", "(IIII)Z", (3, event_type, key, 0))
            .await
    }

    pub async fn content_origin(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<(i32, i32)> {
        let inset_left: i16 = jvm.get_field(this, "org/kwis/msp/lwc/ContainerComponent", "insetLeft", "S").await?;
        let inset_top: i16 = jvm.get_field(this, "org/kwis/msp/lwc/ContainerComponent", "insetTop", "S").await?;
        let offset_x: i32 = jvm.get_field(this, "org/kwis/msp/lwc/ContainerComponent", "offsetX", "I").await?;
        let offset_y: i32 = jvm.get_field(this, "org/kwis/msp/lwc/ContainerComponent", "offsetY", "I").await?;
        Ok((i32::from(inset_left) - offset_x, i32::from(inset_top) - offset_y))
    }

    async fn viewport(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<(i32, i32, i32, i32)> {
        let left = i32::from(
            jvm.get_field::<i16>(this, "org/kwis/msp/lwc/ContainerComponent", "insetLeft", "S")
                .await?,
        );
        let right = i32::from(
            jvm.get_field::<i16>(this, "org/kwis/msp/lwc/ContainerComponent", "insetRight", "S")
                .await?,
        );
        let top = i32::from(jvm.get_field::<i16>(this, "org/kwis/msp/lwc/ContainerComponent", "insetTop", "S").await?);
        let bottom = i32::from(
            jvm.get_field::<i16>(this, "org/kwis/msp/lwc/ContainerComponent", "insetBottom", "S")
                .await?,
        );
        let width: i32 = jvm.get_field(this, "org/kwis/msp/lwc/Component", "w", "I").await?;
        let height: i32 = jvm.get_field(this, "org/kwis/msp/lwc/Component", "h", "I").await?;
        Ok((left, top, (width - left - right).max(0), (height - top - bottom).max(0)))
    }

    #[method(protected)]
    async fn scroll_to(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, dx: i32, dy: i32) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::scrollTo({this:?}, {dx}, {dy})");
        let (_, _, width, height) = Self::viewport(jvm, &this).await?;
        let mut right = width;
        let mut bottom = height;
        for child in Self::children(jvm, &this).await? {
            let x: i32 = jvm.get_field(&child, "org/kwis/msp/lwc/Component", "x", "I").await?;
            let y: i32 = jvm.get_field(&child, "org/kwis/msp/lwc/Component", "y", "I").await?;
            right = right.max(x.saturating_add(jvm.get_field(&child, "org/kwis/msp/lwc/Component", "w", "I").await?));
            bottom = bottom.max(y.saturating_add(jvm.get_field(&child, "org/kwis/msp/lwc/Component", "h", "I").await?));
        }
        if (0..=right - width).contains(&dx) && (0..=bottom - height).contains(&dy) {
            jvm.put_field(&mut this, "org/kwis/msp/lwc/ContainerComponent", "offsetX", "I", dx)
                .await?;
            jvm.put_field(&mut this, "org/kwis/msp/lwc/ContainerComponent", "offsetY", "I", dy)
                .await?;
            let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await?;
            return Ok(true);
        }
        let parent: ClassInstanceRef<Self> = jvm
            .get_field(&this, "org/kwis/msp/lwc/Component", "parent", "Lorg/kwis/msp/lwc/ContainerComponent;")
            .await?;
        if parent.is_null() {
            return Ok(false);
        }
        jvm.invoke_virtual(&parent, "org/kwis/msp/lwc/ContainerComponent", "scrollTo", "(II)Z", (dx, dy))
            .await
    }

    #[method(public)]
    async fn use_frame(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, enabled: bool) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::useFrame({this:?}, {enabled})");
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ContainerComponent", "useFrame", "Z", enabled)
            .await?;
        let _: () = jvm
            .invoke_virtual(&this, "org/kwis/msp/lwc/ContainerComponent", "controlInset", "(Z)V", (enabled,))
            .await?;
        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "invalidate", "()V", ()).await?;
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await
    }

    #[method(protected)]
    async fn control_inset(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, enabled: bool) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::controlInset({this:?}, {enabled})");
        if !enabled {
            for field in ["insetLeft", "insetRight", "insetTop", "insetBottom"] {
                jvm.put_field(&mut this, "org/kwis/msp/lwc/ContainerComponent", field, "S", 0i16).await?;
            }
        }
        Ok(())
    }

    #[method(protected)]
    async fn paint_frame(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, graphics: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::paintFrame({this:?}, {graphics:?})");
        Ok(())
    }

    #[method(protected)]
    async fn paint(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, graphics: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ContainerComponent::paint({this:?}, {graphics:?})");
        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "validate", "()V", ()).await?;
        let _: () = jvm
            .invoke_virtual(
                &this,
                "org/kwis/msp/lwc/Component",
                "paintContent",
                "(Lorg/kwis/msp/lcdui/Graphics;)V",
                (graphics.clone(),),
            )
            .await?;
        if jvm
            .get_field::<bool>(&this, "org/kwis/msp/lwc/ContainerComponent", "useFrame", "Z")
            .await?
        {
            let _: () = jvm
                .invoke_virtual(
                    &this,
                    "org/kwis/msp/lwc/ContainerComponent",
                    "paintFrame",
                    "(Lorg/kwis/msp/lcdui/Graphics;)V",
                    (graphics.clone(),),
                )
                .await?;
        }
        let (left, top, viewport_width, viewport_height) = Self::viewport(jvm, &this).await?;
        let (content_x, content_y) = Self::content_origin(jvm, &this).await?;
        let clip_x: i32 = jvm
            .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "getClipX", "()I", ())
            .await?;
        let clip_y: i32 = jvm
            .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "getClipY", "()I", ())
            .await?;
        let clip_w: i32 = jvm
            .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "getClipWidth", "()I", ())
            .await?;
        let clip_h: i32 = jvm
            .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "getClipHeight", "()I", ())
            .await?;
        for child in Self::children(jvm, &this).await? {
            let x: i32 = jvm.get_field(&child, "org/kwis/msp/lwc/Component", "x", "I").await?;
            let y: i32 = jvm.get_field(&child, "org/kwis/msp/lwc/Component", "y", "I").await?;
            let width: i32 = jvm.get_field(&child, "org/kwis/msp/lwc/Component", "w", "I").await?;
            let height: i32 = jvm.get_field(&child, "org/kwis/msp/lwc/Component", "h", "I").await?;
            if width <= 0 || height <= 0 {
                continue;
            }
            let x = x + content_x;
            let y = y + content_y;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "clipRect",
                    "(IIII)V",
                    (left, top, viewport_width, viewport_height),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "translate", "(II)V", (x, y))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "clipRect", "(IIII)V", (0, 0, width, height))
                .await?;
            let (class, method) = if jvm.is_instance(&**child, "org/kwis/msp/lwc/ContainerComponent") {
                ("org/kwis/msp/lwc/ContainerComponent", "paint")
            } else {
                ("org/kwis/msp/lwc/Component", "paintContent")
            };
            let _: () = jvm
                .invoke_virtual(&child, class, method, "(Lorg/kwis/msp/lcdui/Graphics;)V", (graphics.clone(),))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "translate", "(II)V", (-x, -y))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "setClip",
                    "(IIII)V",
                    (clip_x, clip_y, clip_w, clip_h),
                )
                .await?;
        }
        Ok(())
    }
}
