package com.phonemouse.app;

import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.util.Base64;

import java.io.BufferedReader;
import java.io.BufferedWriter;
import java.io.InputStreamReader;
import java.io.OutputStreamWriter;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.InterfaceAddress;
import java.net.NetworkInterface;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Enumeration;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.LinkedBlockingQueue;

public class NetworkClient {

    public static final int DEFAULT_PORT = 8765;
    public static final int DISCOVERY_PORT = 8766;

    public static class DiscoveredPc {
        public final String name;
        public final String ip;
        public final int port;

        public DiscoveredPc(String name, String ip, int port) {
            this.name = name;
            this.ip = ip;
            this.port = port;
        }
    }

    public interface Listener {
        void onStateChanged(State state, String pcName, String host, String detail);
        void onLatencyUpdated(long rttMs);
    }

    public enum State {
        DISCONNECTED,
        CONNECTING,
        CONNECTED
    }

    private final Handler mainHandler = new Handler(Looper.getMainLooper());
    private final Listener listener;
    private final LinkedBlockingQueue<String> sendQueue = new LinkedBlockingQueue<>(512);

    private volatile boolean active = false;
    private volatile State state = State.DISCONNECTED;
    private volatile String targetHost = "";
    private volatile int targetPort = DEFAULT_PORT;
    private volatile Socket socket;
    private Thread ioThread;
    private Thread writerThread;
    private Thread pingThread;

    public NetworkClient(Listener listener) {
        this.listener = listener;
    }

    public State getState() {
        return state;
    }

    public String getTargetHost() {
        return targetHost;
    }

    public synchronized void connect(String host, int port) {
        disconnect();
        this.targetHost = host.trim();
        this.targetPort = port;
        this.active = true;
        sendQueue.clear();
        notifyState(State.CONNECTING, "", targetHost, "Menghubungkan ke " + targetHost + "...");

        ioThread = new Thread(this::connectionLoop, "PhoneMouse-IO");
        ioThread.start();
    }

    public synchronized void disconnect() {
        active = false;
        sendQueue.clear();
        Socket s = socket;
        socket = null;
        if (s != null) {
            try {
                s.close();
            } catch (Exception ignored) {
            }
        }
        if (ioThread != null) {
            ioThread.interrupt();
            ioThread = null;
        }
        if (writerThread != null) {
            writerThread.interrupt();
            writerThread = null;
        }
        if (pingThread != null) {
            pingThread.interrupt();
            pingThread = null;
        }
        notifyState(State.DISCONNECTED, "", targetHost, "Terputus");
    }

    private void connectionLoop() {
        while (active) {
            Socket s = null;
            try {
                notifyState(State.CONNECTING, "", targetHost, "Menghubungkan ke " + targetHost + "...");
                s = new Socket();
                s.connect(new InetSocketAddress(targetHost, targetPort), 3000);
                s.setTcpNoDelay(true);
                socket = s;

                BufferedWriter writer = new BufferedWriter(
                        new OutputStreamWriter(s.getOutputStream(), StandardCharsets.UTF_8));
                BufferedReader reader = new BufferedReader(
                        new InputStreamReader(s.getInputStream(), StandardCharsets.UTF_8));

                sendQueue.clear();
                String deviceModel = (Build.MANUFACTURER + " " + Build.MODEL).trim();
                sendQueue.offer("HELLO " + deviceModel);

                final Socket activeSocket = s;
                writerThread = new Thread(() -> {
                    try {
                        while (active && socket == activeSocket && !activeSocket.isClosed()) {
                            String cmd = sendQueue.take();
                            writer.write(cmd);
                            writer.write('\n');
                            // Drain any immediately queued commands before flushing to cut syscall overhead
                            int drained = 0;
                            String next;
                            while (drained < 16 && (next = sendQueue.poll()) != null) {
                                writer.write(next);
                                writer.write('\n');
                                drained++;
                            }
                            writer.flush();
                        }
                    } catch (Exception ignored) {
                    }
                }, "PhoneMouse-Writer");
                writerThread.start();

                pingThread = new Thread(() -> {
                    try {
                        while (active && socket == activeSocket && !activeSocket.isClosed()) {
                            sendRaw("P " + System.currentTimeMillis());
                            Thread.sleep(2500);
                        }
                    } catch (Exception ignored) {
                    }
                }, "PhoneMouse-Ping");
                pingThread.start();

                String pcName = targetHost;
                notifyState(State.CONNECTED, pcName, targetHost, "Terhubung");

                String line;
                while (active && (line = reader.readLine()) != null) {
                    line = line.trim();
                    if (line.startsWith("WELCOME ")) {
                        pcName = line.substring(8).trim();
                        notifyState(State.CONNECTED, pcName, targetHost, "Terhubung ke " + pcName);
                    } else if (line.startsWith("PONG ")) {
                        try {
                            long sent = Long.parseLong(line.substring(5).trim());
                            long rtt = Math.max(1L, System.currentTimeMillis() - sent);
                            mainHandler.post(() -> listener.onLatencyUpdated(rtt));
                        } catch (NumberFormatException ignored) {
                        }
                    }
                }
            } catch (Exception e) {
                if (active) {
                    String err = e.getMessage() != null ? e.getMessage() : "Gagal terhubung";
                    notifyState(State.CONNECTING, "", targetHost, "Mencoba ulang (" + err + ")...");
                }
            } finally {
                if (writerThread != null) {
                    writerThread.interrupt();
                }
                if (pingThread != null) {
                    pingThread.interrupt();
                }
                if (s != null) {
                    try {
                        s.close();
                    } catch (Exception ignored) {
                    }
                }
                if (socket == s) {
                    socket = null;
                }
            }

            if (active) {
                try {
                    Thread.sleep(1600);
                } catch (InterruptedException ignored) {
                    break;
                }
            }
        }
    }

    private void notifyState(State newState, String pcName, String host, String detail) {
        this.state = newState;
        mainHandler.post(() -> listener.onStateChanged(newState, pcName, host, detail));
    }

    private void sendRaw(String line) {
        if (state != State.CONNECTED && !line.startsWith("HELLO ")) {
            return;
        }
        if (!sendQueue.offer(line)) {
            sendQueue.poll();
            sendQueue.offer(line);
        }
    }

    public void sendMove(float dx, float dy) {
        if (Math.abs(dx) < 0.01f && Math.abs(dy) < 0.01f) return;
        sendRaw(String.format(Locale.US, "M %.2f %.2f", dx, dy));
    }

    public void sendClick(String button, String action) {
        sendRaw("C " + button + " " + action);
    }

    public void sendScroll(float dx, float dy) {
        if (Math.abs(dx) < 0.01f && Math.abs(dy) < 0.01f) return;
        sendRaw(String.format(Locale.US, "S %.2f %.2f", dx, dy));
    }

    public void sendSpecialKey(String keyName, String action) {
        sendRaw("K " + keyName + " " + action);
    }

    public void sendText(String text) {
        if (text == null || text.isEmpty()) return;
        String b64 = Base64.encodeToString(text.getBytes(StandardCharsets.UTF_8), Base64.NO_WRAP);
        sendRaw("T " + b64);
    }

    public void sendReleaseAll() {
        sendRaw("RELEASE");
    }

    public interface DiscoveryCallback {
        void onComplete(List<DiscoveredPc> pcs);
    }

    public void discoverPcs(DiscoveryCallback callback) {
        new Thread(() -> {
            Map<String, DiscoveredPc> found = new LinkedHashMap<>();
            DatagramSocket udp = null;
            try {
                udp = new DatagramSocket();
                udp.setBroadcast(true);
                udp.setSoTimeout(350);

                byte[] payload = "PHONEMOUSE_DISCOVER".getBytes(StandardCharsets.UTF_8);

                // Broadcast on global address and every active network interface broadcast address
                List<InetAddress> targets = new ArrayList<>();
                targets.add(InetAddress.getByName("255.255.255.255"));
                try {
                    Enumeration<NetworkInterface> ifaces = NetworkInterface.getNetworkInterfaces();
                    while (ifaces != null && ifaces.hasMoreElements()) {
                        NetworkInterface nif = ifaces.nextElement();
                        if (nif.isLoopback() || !nif.isUp()) continue;
                        for (InterfaceAddress ia : nif.getInterfaceAddresses()) {
                            InetAddress bcast = ia.getBroadcast();
                            if (bcast != null && !targets.contains(bcast)) {
                                targets.add(bcast);
                            }
                        }
                    }
                } catch (Exception ignored) {
                }

                for (InetAddress target : targets) {
                    try {
                        DatagramPacket pkt = new DatagramPacket(payload, payload.length, target, DISCOVERY_PORT);
                        udp.send(pkt);
                    } catch (Exception ignored) {
                    }
                }

                long deadline = System.currentTimeMillis() + 1400;
                byte[] buf = new byte[256];
                while (System.currentTimeMillis() < deadline) {
                    try {
                        DatagramPacket resp = new DatagramPacket(buf, buf.length);
                        udp.receive(resp);
                        String text = new String(resp.getData(), 0, resp.getLength(), StandardCharsets.UTF_8).trim();
                        if (text.startsWith("PHONEMOUSE_OK|")) {
                            String[] parts = text.split("\\|");
                            String name = parts.length > 1 ? parts[1] : "Windows PC";
                            int port = parts.length > 2 ? Integer.parseInt(parts[2]) : DEFAULT_PORT;
                            String ip = resp.getAddress().getHostAddress();
                            if (ip != null) {
                                found.put(ip, new DiscoveredPc(name, ip, port));
                            }
                        }
                    } catch (Exception ignored) {
                    }
                }
            } catch (Exception ignored) {
            } finally {
                if (udp != null) {
                    udp.close();
                }
            }
            List<DiscoveredPc> result = new ArrayList<>(found.values());
            mainHandler.post(() -> callback.onComplete(result));
        }, "PhoneMouse-Discover").start();
    }
}
