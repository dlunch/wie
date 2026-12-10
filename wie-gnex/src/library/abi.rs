use core::fmt::{self, Display, Formatter};

macro_rules! library {
    ($($service:ident($operation:ident) { $($name:ident: $($numbers:pat => ($count:literal, $returns:literal));+,)* })*) => {
        #[derive(Clone, Copy)]
        pub enum Function {
            $($service($operation),)*
        }

        $(
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub enum $operation { $($name,)* }
        )*

        impl Display for Function {
            fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
                match self {
                    $(Self::$service(operation) => write!(formatter, "{operation:?}"),)*
                }
            }
        }

        pub fn lookup(gnex: bool, number: u32) -> Option<(Function, usize, bool)> {
            match (gnex, number) {
                $($($($numbers => Some((Function::$service($operation::$name), $count, $returns)),)+)*)*
                _ => None,
            }
        }
    };
}

library! {
    Graphics(GraphicsFn) {
        Clear: (false, 6) | (true, 54) => (1, false),
        ClearBlack: (false, 5) | (true, 59) => (0, false),
        ClearRGB: (true, 56) => (3, false),
        ClearWhite: (false, 4) | (true, 58) => (0, false),
        CopyImage: (false, 30) | (true, 0x10000) => (3, false),
        CopyImageDir: (false, 31) | (true, 0x10001) => (4, false),
        CopyImageDirPal: (false, 33) | (true, 0x10003) => (5, false),
        CopyImageEx: (true, 0x10004) => (7, false),
        CopyImagePal: (false, 32) | (true, 0x10002) => (4, false),
        CopyImagePalEx: (true, 0x10005) => (8, false),
        CopyImageTile: (true, 256) => (9, false),
        CopyLCD: (true, 83) => (1, false),
        DrawEllipse: (false, 19) | (true, 75) => (4, false),
        DrawHLine: (false, 15) | (true, 67) => (3, false),
        DrawLine: (false, 14) | (true, 66) => (4, false),
        DrawRect: (false, 17) | (true, 69) => (4, false),
        DrawRectRound: (false, 122) | (true, 72) => (5, false),
        DrawStr: (false, 25) | (true, 85) => (3, false),
        DrawStr2: (false, 126) | (true, 89) => (4, false),
        DrawStrEx: (true, 91) => (9, false),
        DrawStrSolid: (false, 26) | (true, 86) => (3, false),
        DrawText: (false, 27) | (true, 87) => (3, false),
        DrawTextSolid: (false, 28) => (3, false),
        DrawVLine: (false, 16) | (true, 68) => (3, false),
        FillEllipse: (false, 20) | (true, 76) => (4, false),
        FillPoly: (true, 80) => (3, false),
        FillRect: (false, 18) | (true, 70) => (4, false),
        FillRectEx: (true, 71) => (5, false),
        FillRectRound: (false, 123) | (true, 73) => (5, false),
        Flush: (false, 39) | (true, 95) => (0, false),
        FlushPartial: (true, 96) => (4, false),
        GetClip: (true, 14) => (1, false),
        GetFontHeight: (true, 31) => (0, true),
        GetFontWidth: (true, 30) => (0, true),
        GetImageAlpha: (true, 22) => (0, true),
        GetPaletteColorRGB: (true, 21) => (3, true),
        GetPixel: (true, 18) => (2, true),
        GetStrWidth: (true, 32) => (1, true),
        InvertRect: (false, 124) | (true, 74) => (4, false),
        PutPixel: (false, 7) | (true, 60) => (3, false),
        PutPixelDev: (true, 61) => (3, false),
        PutPixelRGB: (true, 62) => (5, false),
        RGBToIndex: (true, 63) => (3, true),
        ResetClip: (false, 120) | (true, 35) => (0, false),
        RestoreLCD: (false, 38) | (true, 82) => (0, false),
        SaveLCD: (false, 37) | (true, 81) => (0, false),
        ScrollLCD: (false, 125) | (true, 84) => (4, false),
        SetActiveBuffer: (true, 36) => (1, false),
        SetClip: (false, 119) | (true, 34) => (4, false),
        SetColor: (false, 13) | (true, 38) => (1, false),
        SetColorRGB: (true, 39) => (3, false),
        SetFont: (true, 41) => (1, false),
        SetFontAlign: (true, 43) => (1, false),
        SetFontColor: (true, 42) => (2, false),
        SetFontStyle: (true, 44) => (1, false),
        SetFontType: (true, 40) => (4, false),
        SetGamma: (false, 8) | (true, 37) => (1, false),
        SetImageAlpha: (true, 48) => (1, false),
        SetImageMirror: (true, 50) => (1, false),
        SetImageZoom: (true, 49) => (1, false),
        SetPalette: (false, 29) | (true, 45) => (2, false),
        SetPaletteColorRGB: (true, 47) => (5, true),
        SetStrAlign: (false, 24) => (1, false),
        SetStrColor: (false, 23) => (2, false),
        SetStrFont: (false, 22) => (1, false),
        SetStrType: (false, 21) => (4, false),
        StretchCopyImage: (true, 391) => (5, false),
        StretchCopyImageDir: (true, 392) => (6, false),
        StretchCopyImageEx: (true, 479) => (8, false),
        StretchCopyImageHSEx: (true, 478) => (8, false),
    }
    Files(FileFn) {
        FileClose: (true, 100) => (1, true),
        FileDel: (true, 101) => (1, true),
        FileGetFreeSpace: (true, 97) => (0, true),
        FileOpen: (true, 99) => (2, true),
        FileReadInt: (true, 105) => (3, true),
        FileReadMedia: (true, 106) => (4, true),
        FileSeek: (true, 102) => (3, true),
        FileTest: (true, 107) => (1, true),
        FileWriteInt: (true, 103) => (3, true),
        FileWriteMedia: (true, 104) => (4, true),
        GetUserNV: (false, 71) | (true, 147) => (2, false),
        PutUserNV: (false, 72) | (true, 148) => (2, false),
    }
    Math(MathFn) {
        Abs: (false, 82) | (true, 203) => (1, true),
        AddFloat: (true, 793) => (2, true),
        ArcCos100: (false, 88) | (true, 209) => (1, true),
        ArcSin100: (false, 87) | (true, 208) => (1, true),
        ArcTan100: (false, 89) | (true, 210) => (1, true),
        ArrayToArray: (false, 100) | (true, 222) => (4, false),
        ArrayToVar: (false, 99) | (true, 221) => (4, false),
        Avr: (true, 212) => (2, true),
        CompareFloat: (true, 806) => (3, true),
        Cos100: (false, 85) | (true, 206) => (1, true),
        DivFloat: (true, 796) => (2, true),
        FindMax: (false, 96) | (true, 218) => (2, true),
        FindMin: (false, 97) | (true, 219) => (2, true),
        FixedToFloat: (true, 805) => (1, true),
        FloatToFixed: (true, 804) => (1, true),
        FloatToInt: (true, 803) => (1, true),
        HitCheck: (false, 102) | (true, 224) => (3, true),
        MakeFloat: (true, 792) => (2, true),
        Max: (false, 92) | (true, 214) => (2, true),
        Max3: (false, 93) => (3, true),
        Min: (false, 94) | (true, 216) => (2, true),
        Min3: (false, 95) => (3, true),
        MultFloat: (true, 795) => (2, true),
        Rand: (false, 80) | (true, 201) => (2, true),
        RandRatio: (false, 81) | (true, 202) => (1, true),
        RandSeed: (false, 79) | (true, 200) => (1, false),
        Sgn: (false, 83) | (true, 204) => (1, true),
        Sin100: (false, 84) | (true, 205) => (1, true),
        Sqrt: (true, 211) => (1, true),
        SubFloat: (true, 794) => (2, true),
        Tan100: (false, 86) | (true, 207) => (1, true),
    }
    Memory(MemoryFn) {
        AsciiToInt: (false, 50) | (true, 167) => (1, true),
        GetByte: (false, 52) | (true, 170) => (2, true),
        GetBytes: (false, 54) | (true, 172) => (4, false),
        GetChar: (false, 48) | (true, 165) => (2, true),
        GetMediaSize: (false, 40) | (true, 157) => (1, true),
        IntToAscii: (false, 51) | (true, 168) => (2, false),
        MakeStr1: (false, 57) | (true, 174) => (3, false),
        MakeStr2: (false, 58) | (true, 175) => (4, false),
        MakeStr3: (false, 59) | (true, 176) => (5, false),
        MakeStr4: (false, 60) | (true, 177) => (6, false),
        MakeStr5: (false, 61) | (true, 178) => (7, false),
        MakeStrStr: (false, 56) | (true, 173) => (3, false),
        MemCpyInt: (true, 190) => (3, false),
        MemCpyIntToMedia: (true, 192) => (4, false),
        MemCpyMedia: (true, 191) => (5, false),
        MemCpyMediaToInt: (true, 193) => (4, false),
        MemSetInt: (true, 197) => (3, false),
        PutByte: (false, 53) | (true, 169) => (3, false),
        PutBytes: (false, 55) | (true, 171) => (4, false),
        PutChar: (false, 49) | (true, 166) => (3, false),
        // Compiled GVM callers consume no result.
        SetMediaSize: (false, 41) => (2, false); (true, 158) => (2, true),
        StrCat: (false, 46) | (true, 163) => (2, false),
        StrCmp: (false, 47) | (true, 164) => (2, true),
        StrCpy: (false, 44) | (true, 161) => (2, false),
        StrInit: (false, 42) | (true, 159) => (2, false),
        StrLen: (false, 43) | (true, 160) => (1, true),
        StrSub: (false, 45) | (true, 162) => (4, false),
    }
    Sound(SoundFn) {
        PlaySound: (false, 63) | (true, 130) => (1, false),
        PlaySoundEx: (true, 134) => (2, false),
        StopSound: (false, 64) | (true, 131) => (0, false),
        StopSoundEx: (true, 135) => (1, false),
    }
    System(SystemFn) {
        Exit: (false, 116) | (true, 225) => (0, false),
        FreeInt: (true, 183) => (1, true),
        GetDate: (false, 103) | (true, 4) => (1, false),
        GetFreeMemory: (true, 181) => (0, true),
        GetHwConfig: (false, 0) | (true, 0) => (1, false),
        GetSysInfo: (true, 472) => (2, true),
        GetSysMdn: (true, 390) => (1, false),
        GetSysMin: (false, 1) | (true, 1) => (1, false),
        GetSysUserID: (false, 2) | (true, 2) => (1, true),
        GetTick: (true, 155) => (1, true),
        GetTime: (false, 104) | (true, 5) => (1, false),
        MallocInt: (true, 182) => (1, true),
        ResetTick: (true, 156) => (1, false),
        ResetTimer: (false, 76) | (true, 152) => (0, false),
        ResetTimer1: (false, 77) | (true, 153) => (0, false),
        ResetTimer2: (false, 78) | (true, 154) => (0, false),
        SetTimer: (false, 73) | (true, 149) => (2, false),
        SetTimer1: (false, 74) | (true, 150) => (2, false),
        SetTimer2: (false, 75) | (true, 151) => (2, false),
        SetVolume: (true, 139) => (1, false),
        StartVib: (false, 67) | (true, 142) => (1, false),
        StopVib: (false, 68) | (true, 143) => (0, false),
        StrInput: (false, 62) | (true, 179) => (2, false),
        StrInput2: (false, 128) | (true, 180) => (4, false),
    }
    Stub(StubFn) {
        BackToBrowser: (false, 115) | (true, 7) => (1, false),
        Download: (false, 114) => (6, false),
        FileGetInfo: (true, 98) => (2, true),
        LockChatMode: (false, 105) => (1, false),
        NetConnect: (false, 130) | (true, 257) => (2, false),
        NetDisconnect: (false, 131) | (true, 258) => (0, false),
        NetSend: (false, 108) | (true, 260) => (2, false),
        NetState: (false, 129) | (true, 261) => (0, true),
        SetBackLight: (false, 70) | (true, 145) => (1, false),
        SetKeyTone: (false, 69) | (true, 144) => (1, false),
        SetStrEdit: (true, 812) => (2, true),
        SetStrEditStyle: (true, 811) => (7, false),
        SetSystemOperation: (true, 483) => (3, true),
        ShowStrEdit: (true, 810) => (6, true),
        SockClose: (true, 112) => (1, true),
        SockConnect: (true, 114) => (3, true),
        SockOpen: (true, 111) => (1, true),
        SockRecvInt: (true, 119) => (3, true),
        SockRecvMedia: (true, 120) => (4, true),
        SockSendMedia: (true, 116) => (4, true),
    }
}
