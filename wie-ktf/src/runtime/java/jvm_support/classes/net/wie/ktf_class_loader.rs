use alloc::boxed::Box;

use bytemuck::cast_slice;
use jvm::{
    ClassInstanceRef, Jvm, Result as JvmResult,
    runtime::{JavaIoInputStream, JavaLangString},
};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{
    io::InputStream,
    lang::{Class, ClassLoader, String},
};
use wipi_types::ktf::ExeInterfaceFunctions;

use wie_backend::System;
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, write_null_terminated_string_bytes};

use crate::runtime::{
    init::load_native,
    java::jvm_support::{JavaClassDefinition, KtfJvmSupport},
};

#[derive(Clone)]
pub struct ClassLoaderContext {
    pub core: ArmCore,
    pub system: System,
}

// class net.wie.KtfClassLoader
#[java_class(name = "net/wie/KtfClassLoader", extends = "java/lang/ClassLoader", public)]
pub struct KtfClassLoader {
    #[field(private)]
    nativeFunctions: i32,
    #[field(private, static)]
    instance: ClassInstanceRef<Self>,
}

#[java_methods]
impl KtfClassLoader {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        context: &mut ClassLoaderContext,
        mut this: ClassInstanceRef<Self>,
        parent: ClassInstanceRef<ClassLoader>,
        binary_name: ClassInstanceRef<String>,
        ptr_class_base: i32,
        ptr_current_jvm_thread_context: i32,
    ) -> JvmResult<()> {
        tracing::debug!("net.wie.KtfClassLoader::<init>({this:?}, {parent:?}, {binary_name:?})");

        let _: () = jvm
            .invoke_special(&this, "java/lang/ClassLoader", "<init>", "(Ljava/lang/ClassLoader;)V", (parent,))
            .await?;

        jvm.put_static_field("net/wie/KtfClassLoader", "instance", "Lnet/wie/KtfClassLoader;", this.clone())
            .await?;

        // load client.bin
        let name_rust = JavaLangString::to_rust_string(jvm, &binary_name).await?;
        let data_stream: ClassInstanceRef<InputStream> = jvm
            .invoke_virtual(
                &this,
                "net/wie/KtfClassLoader",
                "getResourceAsStream",
                "(Ljava/lang/String;)Ljava/io/InputStream;",
                (binary_name,),
            )
            .await?;
        let data = JavaIoInputStream::read_until_end(jvm, &data_stream).await?;

        // load binary
        let native_functions = match load_native(
            &mut context.core,
            &context.system,
            jvm,
            &name_rust,
            cast_slice(&data),
            ptr_class_base as _,
            ptr_current_jvm_thread_context as _,
        )
        .await
        {
            Ok(functions) => functions,
            Err(error) => return Err(KtfJvmSupport::to_java_err(jvm, &context.core, error).await),
        };

        jvm.put_field(&mut this, "net/wie/KtfClassLoader", "nativeFunctions", "I", native_functions as i32)
            .await?;

        Ok(())
    }

    #[method(public)]
    async fn load_class(
        jvm: &Jvm,
        _: &mut ClassLoaderContext,
        this: ClassInstanceRef<Self>,
        name: ClassInstanceRef<String>,
    ) -> JvmResult<ClassInstanceRef<Class>> {
        tracing::debug!("net.wie.KtfClassLoader::loadClass({this:?}, {name:?})");

        let class: ClassInstanceRef<Class> = jvm
            .invoke_virtual(
                &this,
                "net/wie/KtfClassLoader",
                "findLoadedClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                (name.clone(),),
            )
            .await?;
        if !class.is_null() {
            return Ok(class);
        }

        // The JVM runtime creates arrays; native definitions take precedence over JAR bytecode.
        if !JavaLangString::to_rust_string(jvm, &name).await?.starts_with('[') {
            let class: ClassInstanceRef<Class> = jvm
                .invoke_virtual(
                    &this,
                    "net/wie/KtfClassLoader",
                    "findClass",
                    "(Ljava/lang/String;)Ljava/lang/Class;",
                    (name.clone(),),
                )
                .await?;
            if !class.is_null() {
                return Ok(class);
            }
        }

        jvm.invoke_special(
            &this,
            "java/lang/ClassLoader",
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            (name,),
        )
        .await
    }

    #[method(protected)]
    async fn find_class(
        jvm: &Jvm,
        context: &mut ClassLoaderContext,
        this: ClassInstanceRef<Self>,
        name: ClassInstanceRef<String>,
    ) -> JvmResult<ClassInstanceRef<Class>> {
        tracing::debug!("net.wie.KtfClassLoader::findClass({this:?}, {name:?})");

        let ptr_native_functions: i32 = jvm.get_field(&this, "net/wie/KtfClassLoader", "nativeFunctions", "I").await?;

        if ptr_native_functions == 0 {
            return Ok(None.into());
        }
        let core = &mut context.core;
        let native_functions: ExeInterfaceFunctions = match read_generic(core, ptr_native_functions as u32) {
            Ok(functions) => functions,
            Err(error) => return Err(KtfJvmSupport::to_java_err(jvm, core, error).await),
        };
        if native_functions.fn_get_class == 0 {
            return Ok(None.into());
        }

        let name = JavaLangString::to_rust_string(jvm, &name).await?.replace('.', "/");
        let ptr_raw = match Self::find_native_class(core, native_functions.fn_get_class, &name).await {
            Ok(ptr) => ptr,
            Err(error) => return Err(KtfJvmSupport::to_java_err(jvm, core, error).await),
        };

        if ptr_raw != 0 {
            let class = JavaClassDefinition::from_raw(ptr_raw, &context.core);
            jvm.register_class(Box::new(class), Some(this.into())).await?;

            Ok(jvm.resolve_class(&name).await?.java_class().into())
        } else {
            Ok(None.into())
        }
    }
}

impl KtfClassLoader {
    async fn find_native_class(core: &mut ArmCore, fn_get_class: u32, name: &str) -> Result<u32> {
        let size = (name.len() + 1) as u32;
        let ptr_name = Allocator::alloc(core, size)?;
        let result = match write_null_terminated_string_bytes(core, ptr_name, name.as_bytes()) {
            Ok(()) => core.run_function(fn_get_class, &[ptr_name]).await,
            Err(error) => Err(error),
        };
        let freed = Allocator::free(core, ptr_name, size);
        let ptr_raw = result?;
        freed?;
        Ok(ptr_raw)
    }
}
