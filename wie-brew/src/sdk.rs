use bytemuck::{Pod, Zeroable};

use wie_backend::canvas::Clip;

pub const AEESTDLIB_VER: u32 = 0x0001_0000;

pub const EVT_APP_START: u32 = 0;
pub const EVT_APP_STOP: u32 = 1;
pub const EVT_KEY: u32 = 0x100;
pub const EVT_KEY_PRESS: u32 = 0x101;
pub const EVT_KEY_RELEASE: u32 = 0x102;
pub const EVT_KEY_HELD: u32 = 0x103;
pub const AVK_0: u32 = 0xe021;
pub const AVK_1: u32 = 0xe022;
pub const AVK_2: u32 = 0xe023;
pub const AVK_3: u32 = 0xe024;
pub const AVK_4: u32 = 0xe025;
pub const AVK_5: u32 = 0xe026;
pub const AVK_6: u32 = 0xe027;
pub const AVK_7: u32 = 0xe028;
pub const AVK_8: u32 = 0xe029;
pub const AVK_9: u32 = 0xe02a;
pub const AVK_STAR: u32 = 0xe02b;
pub const AVK_POUND: u32 = 0xe02c;
pub const AVK_END: u32 = 0xe02e;
pub const AVK_SEND: u32 = 0xe02f;
pub const AVK_CLR: u32 = 0xe030;
pub const AVK_UP: u32 = 0xe031;
pub const AVK_DOWN: u32 = 0xe032;
pub const AVK_LEFT: u32 = 0xe033;
pub const AVK_RIGHT: u32 = 0xe034;
pub const AVK_SELECT: u32 = 0xe035;
pub const AVK_SOFT1: u32 = 0xe036;
pub const AVK_SOFT2: u32 = 0xe037;
pub const AVK_VOLUME_UP: u32 = 0xe047;
pub const AVK_VOLUME_DOWN: u32 = 0xe048;

pub const SUCCESS: u32 = 0;
pub const EFAILED: u32 = 1;
pub const ENOMEMORY: u32 = 2;
pub const ECLASSNOTSUPPORT: u32 = 3;
pub const EINVALIDTIME: u32 = 9;
pub const EBADPARM: u32 = 14;
pub const EUNSUPPORTED: u32 = 20;

pub const AEECLSID_DISPLAY: u32 = 0x01001001;
pub const AEECLSID_HEAP: u32 = 0x01001002;
pub const AEECLSID_FILEMGR: u32 = 0x01001003;
pub const AEECLSID_SOUND: u32 = 0x0100100b;
pub const AEECLSID_SOUNDPLAYER: u32 = 0x01002000;
pub const AEECLSID_NET: u32 = 0x01001105;
pub const AEECLSID_EB_KTF_COM: u32 = 0x018000fc;
pub const AEECLSID_EB_KTF_SYSTEM: u32 = 0x018000fe;
pub const AEECLSID_GRAPHICS: u32 = 0x01002001;
pub const AEECLSID_TEXTCTL: u32 = 0x01003009;
pub const AEECLSID_TAPI: u32 = 0x01001007;
pub const AEECLSID_DBMGR: u32 = 0x01001008;
pub const AEECLSID_MEMASTREAM: u32 = 0x0100100c;
pub const AEECLSID_WINBMP: u32 = 0x01004001;
pub const AEECLSID_WEBUTIL: u32 = 0x01005001;
pub const AEECLSID_MEDIAMIDI: u32 = 0x01005501;

pub const HTYPE_VIEWER: u32 = 0;

pub const AEE_NET_ERROR: u32 = u32::MAX;
pub const AEE_NET_EFAULT: u32 = 0x203;
pub const AEE_NET_ESOCKNOSUPPORT: u32 = 0x207;
pub const AEE_NET_ENOTCONN: u32 = 0x210;
pub const AEE_NET_ENETDOWN: u32 = 0x216;
pub const AEE_SOCK_DGRAM: u32 = 1;

// AEERect
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Rect {
    pub x: i16,
    pub y: i16,
    pub dx: i16,
    pub dy: i16,
}

// AEEImageInfo
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct ImageInfo {
    pub width: u16,
    pub height: u16,
    pub colors: u16,
    pub animated: u8,
    pub padding: u8,
    pub frame_width: u16,
}

impl From<Rect> for Clip {
    fn from(rect: Rect) -> Self {
        Clip {
            x: rect.x.into(),
            y: rect.y.into(),
            width: rect.dx.max(0) as u32,
            height: rect.dy.max(0) as u32,
        }
    }
}
