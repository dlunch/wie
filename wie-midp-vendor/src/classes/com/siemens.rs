mod bitmap;
mod color_game;
mod game;
mod io;
mod lcdui;
mod media;
mod monochrome_game;

pub use monochrome_game::ExtendedImage;
use wie_jvm_support::WieJavaClassProto;

pub fn get_protos() -> [WieJavaClassProto; 24] {
    [
        io::Connection::as_proto(),
        io::ConnectionListener::as_proto(),
        game::Light::as_proto(),
        game::Melody::as_proto(),
        game::MelodyComposer::as_proto(),
        game::Sound::as_proto(),
        game::Vibrator::as_proto(),
        color_game::GameCanvas::as_proto(),
        color_game::Layer::as_proto(),
        color_game::LayerManager::as_proto(),
        color_game::Sprite::as_proto(),
        media::Manager::as_proto(),
        media::Player::as_proto(),
        media::PlayerAdapter::as_proto(),
        bitmap::Image::as_proto(),
        monochrome_game::ExtendedImage::as_proto(),
        monochrome_game::GraphicObject::as_proto(),
        monochrome_game::GraphicObjectManager::as_proto(),
        monochrome_game::Sprite::as_proto(),
        lcdui::Command::as_proto(),
        lcdui::Displayable::as_proto(),
        lcdui::Form::as_proto(),
        lcdui::KeyDispatcher::as_proto(),
        lcdui::Resource::as_proto(),
    ]
}
