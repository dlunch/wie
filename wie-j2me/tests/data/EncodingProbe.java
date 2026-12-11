import javax.microedition.midlet.MIDlet;

public final class EncodingProbe extends MIDlet {
    protected void startApp() {
        if (!"ISO-8859-1".equals(System.getProperty("microedition.encoding"))) {
            throw new IllegalStateException("Unexpected advertised encoding");
        }
        if (new String(new byte[] { (byte) 0x91 }, 0, 1).charAt(0) != 0x91) {
            throw new IllegalStateException("Unexpected decoded glyph index");
        }
        notifyDestroyed();
    }

    protected void pauseApp() {}
    protected void destroyApp(boolean unconditional) {}
}
