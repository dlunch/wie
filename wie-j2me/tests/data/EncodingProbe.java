import javax.microedition.midlet.MIDlet;

public final class EncodingProbe extends MIDlet {
    protected void startApp() {
        if (!"EUC-KR".equals(System.getProperty("microedition.encoding"))) {
            throw new IllegalStateException("Unexpected advertised encoding");
        }
        if (new String(new byte[] { (byte) 0xB0, (byte) 0xA1 }, 0, 2).charAt(0) != '\uAC00') {
            throw new IllegalStateException("Unexpected decoded character");
        }
        notifyDestroyed();
    }

    protected void pauseApp() {}
    protected void destroyApp(boolean unconditional) {}
}
