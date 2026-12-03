#![no_std]
extern crate alloc;

pub mod classes;

use wie_jvm_support::WieJavaClassProto;

pub fn get_protos() -> [WieJavaClassProto; 24] {
    [
        classes::com::nokia::mid::ui::DeviceControl::as_proto(),
        classes::com::nokia::mid::ui::DirectGraphics::as_proto(),
        classes::net::wie::NokiaDirectGraphics::as_proto(),
        classes::com::nokia::mid::ui::DirectUtils::as_proto(),
        classes::com::nokia::mid::ui::FullCanvas::as_proto(),
        classes::com::siemens::mp::NotAllowedException::as_proto(),
        classes::com::siemens::mp::game::ExtendedImage::as_proto(),
        classes::com::siemens::mp::game::GraphicObject::as_proto(),
        classes::com::siemens::mp::game::GraphicObjectManager::as_proto(),
        classes::com::siemens::mp::game::Light::as_proto(),
        classes::com::siemens::mp::game::Melody::as_proto(),
        classes::com::siemens::mp::game::MelodyComposer::as_proto(),
        classes::com::siemens::mp::game::Sound::as_proto(),
        classes::com::siemens::mp::game::Sprite::as_proto(),
        classes::com::siemens::mp::game::TiledBackground::as_proto(),
        classes::com::siemens::mp::game::Vibrator::as_proto(),
        classes::com::siemens::mp::gsm::SMS::as_proto(),
        classes::com::siemens::mp::io::Connection::as_proto(),
        classes::com::siemens::mp::io::ConnectionListener::as_proto(),
        classes::com::siemens::mp::misc::Debug::as_proto(),
        classes::com::siemens::mp::misc::NativeMem::as_proto(),
        classes::com::siemens::mp::misc::StringConverter::as_proto(),
        classes::com::siemens::mp::ui::Image::as_proto(),
        classes::com::vodafone::v10::system::device::DeviceControl::as_proto(),
    ]
}
