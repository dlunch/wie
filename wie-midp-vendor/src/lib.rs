#![no_std]
extern crate alloc;

pub mod classes;

use wie_jvm_support::WieJavaClassProto;

pub fn get_protos() -> [WieJavaClassProto; 43] {
    [
        classes::com::nokia::mid::sound::Sound::as_proto(),
        classes::com::nokia::mid::sound::SoundListener::as_proto(),
        classes::com::nokia::mid::ui::DeviceControl::as_proto(),
        classes::com::nokia::mid::ui::DirectGraphics::as_proto(),
        classes::net::wie::NokiaDirectGraphics::as_proto(),
        classes::com::nokia::mid::ui::DirectUtils::as_proto(),
        classes::com::nokia::mid::ui::FullCanvas::as_proto(),
        classes::com::siemens::mp::NotAllowedException::as_proto(),
        classes::com::siemens::mp::color_game::GameCanvas::as_proto(),
        classes::com::siemens::mp::color_game::Layer::as_proto(),
        classes::com::siemens::mp::color_game::LayerManager::as_proto(),
        classes::com::siemens::mp::color_game::Sprite::as_proto(),
        classes::com::siemens::mp::color_game::TiledLayer::as_proto(),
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
        classes::com::siemens::mp::io::File::as_proto(),
        classes::com::siemens::mp::media::Control::as_proto(),
        classes::com::siemens::mp::media::Controllable::as_proto(),
        classes::com::siemens::mp::media::Manager::as_proto(),
        classes::com::siemens::mp::media::MediaException::as_proto(),
        classes::com::siemens::mp::media::Player::as_proto(),
        classes::com::siemens::mp::media::PlayerListener::as_proto(),
        classes::com::siemens::mp::media::control::VolumeControl::as_proto(),
        classes::com::siemens::mp::misc::Debug::as_proto(),
        classes::com::siemens::mp::misc::NativeMem::as_proto(),
        classes::com::siemens::mp::misc::StringConverter::as_proto(),
        classes::com::siemens::mp::ui::Image::as_proto(),
        classes::com::vodafone::v10::sound::Sound::as_proto(),
        classes::com::vodafone::v10::sound::SoundPlayer::as_proto(),
        classes::com::vodafone::v10::sound::SoundTrack::as_proto(),
        classes::com::vodafone::v10::system::device::DeviceControl::as_proto(),
        classes::net::wie::SiemensPlayer::as_proto(),
    ]
}
