    // Wadhu SMS Gateway: SmsManager send for local SIM radio.
    // Inserted by scripts/apply-android-activity-bridge.sh — do not edit in vendor.
    // Marker: wadhuSmsPieceEnds

    public boolean sendSms(String to, String body) {
        try {
            if (to == null || to.trim().isEmpty()) {
                Log.e(LOG_TAG, "sendSms: empty destination");
                return false;
            }
            if (body == null) {
                body = "";
            }
            if (checkSelfPermission(android.Manifest.permission.SEND_SMS)
                    != android.content.pm.PackageManager.PERMISSION_GRANTED) {
                Log.e(LOG_TAG, "sendSms: SEND_SMS not granted");
                return false;
            }
            // API 31+: Context.getSystemService. Older: SmsManager.getDefault via
            // reflection so the compile SDK does not emit a deprecation warning.
            android.telephony.SmsManager sms = null;
            if (android.os.Build.VERSION.SDK_INT >= 31) {
                sms = getSystemService(android.telephony.SmsManager.class);
            } else {
                try {
                    java.lang.reflect.Method m =
                            android.telephony.SmsManager.class.getMethod("getDefault");
                    sms = (android.telephony.SmsManager) m.invoke(null);
                } catch (Exception reflectEx) {
                    Log.e(LOG_TAG, "sendSms: SmsManager.getDefault reflect failed", reflectEx);
                }
            }
            if (sms == null) {
                Log.e(LOG_TAG, "sendSms: no SmsManager");
                return false;
            }
            java.util.ArrayList<String> parts = sms.divideMessage(body);
            if (parts == null || parts.size() <= 1) {
                sms.sendTextMessage(to.trim(), null, body, null, null);
            } else {
                sms.sendMultipartTextMessage(to.trim(), null, parts, null, null);
            }
            return true;
        } catch (Exception e) {
            Log.e(LOG_TAG, "sendSms failed", e);
            return false;
        }
    }

    public String smsRadioStatus() {
        try {
            if (checkSelfPermission(android.Manifest.permission.SEND_SMS)
                    != android.content.pm.PackageManager.PERMISSION_GRANTED) {
                return "permission_needed";
            }
            android.telephony.TelephonyManager tm =
                    (android.telephony.TelephonyManager) getSystemService(TELEPHONY_SERVICE);
            if (tm == null) {
                return "no_telephony";
            }
            int state = tm.getSimState();
            if (state != android.telephony.TelephonyManager.SIM_STATE_READY) {
                return "sim_not_ready:" + state;
            }
            return "ready";
        } catch (Exception e) {
            Log.e(LOG_TAG, "smsRadioStatus failed", e);
            return "error";
        }
    }

    // Keep the gateway answering while another app is on screen or the screen
    // is off. Without a foreground service Android freezes this process as soon
    // as it leaves the screen: the LAN socket stops answering and every client's
    // SMS waits until someone opens SMS Gateway again (seen on a vivo V2311,
    // Android 15, 2026-12-20). Called from Rust once the LAN gateway is up.
    public boolean keepGatewayAlive(boolean on) {
        try {
            android.content.Intent intent =
                    new android.content.Intent(this, GatewayKeepAliveService.class);
            if (!on) {
                stopService(intent);
                return true;
            }
            if (android.os.Build.VERSION.SDK_INT >= 26) {
                startForegroundService(intent);
            } else {
                startService(intent);
            }
            return true;
        } catch (Exception e) {
            Log.e(LOG_TAG, "keepGatewayAlive failed", e);
            return false;
        }
    }

    /** Foreground service that keeps the process, Wi-Fi and broadcast discovery awake. */
    public static class GatewayKeepAliveService extends android.app.Service {
        private static final String CHANNEL_ID = "wadhu_sms_gateway_live";
        private static final int NOTIFICATION_ID = 18765;
        private android.os.PowerManager.WakeLock wakeLock;
        private android.net.wifi.WifiManager.WifiLock wifiLock;
        private android.net.wifi.WifiManager.MulticastLock multicastLock;

        @Override
        public android.os.IBinder onBind(android.content.Intent intent) {
            return null;
        }

        @Override
        public int onStartCommand(android.content.Intent intent, int flags, int startId) {
            try {
                android.app.Notification notification = buildNotification();
                if (android.os.Build.VERSION.SDK_INT >= 29) {
                    startForeground(NOTIFICATION_ID, notification,
                            android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE);
                } else {
                    startForeground(NOTIFICATION_ID, notification);
                }
            } catch (Exception e) {
                Log.e("Makepad", "GatewayKeepAliveService startForeground failed", e);
                stopSelf();
                return START_NOT_STICKY;
            }
            acquireLocks();
            return START_STICKY;
        }

        @Override
        public void onDestroy() {
            releaseLocks();
            super.onDestroy();
        }

        @SuppressWarnings("deprecation")
        private android.app.Notification buildNotification() {
            android.app.Notification.Builder builder;
            if (android.os.Build.VERSION.SDK_INT >= 26) {
                android.app.NotificationManager nm =
                        (android.app.NotificationManager) getSystemService(NOTIFICATION_SERVICE);
                if (nm != null && nm.getNotificationChannel(CHANNEL_ID) == null) {
                    android.app.NotificationChannel channel = new android.app.NotificationChannel(
                            CHANNEL_ID, "Gateway running",
                            android.app.NotificationManager.IMPORTANCE_LOW);
                    channel.setDescription("Shown while this phone sends SMS for your apps");
                    nm.createNotificationChannel(channel);
                }
                builder = new android.app.Notification.Builder(this, CHANNEL_ID);
            } else {
                builder = new android.app.Notification.Builder(this);
            }
            builder.setContentTitle("SMS Gateway is on")
                    .setContentText("Apps on your Wi-Fi can send SMS through this phone")
                    .setSmallIcon(getApplicationInfo().icon)
                    .setOngoing(true);
            android.content.Intent launch =
                    getPackageManager().getLaunchIntentForPackage(getPackageName());
            if (launch != null) {
                builder.setContentIntent(android.app.PendingIntent.getActivity(
                        this, 0, launch, android.app.PendingIntent.FLAG_IMMUTABLE));
            }
            return builder.build();
        }

        @SuppressWarnings("deprecation")
        private void acquireLocks() {
            try {
                if (wakeLock == null) {
                    android.os.PowerManager pm =
                            (android.os.PowerManager) getSystemService(POWER_SERVICE);
                    if (pm != null) {
                        wakeLock = pm.newWakeLock(
                                android.os.PowerManager.PARTIAL_WAKE_LOCK, "wadhu:sms-gateway");
                        wakeLock.setReferenceCounted(false);
                        wakeLock.acquire();
                    }
                }
                android.net.wifi.WifiManager wm = (android.net.wifi.WifiManager)
                        getApplicationContext().getSystemService(WIFI_SERVICE);
                if (wm != null) {
                    if (wifiLock == null) {
                        int mode = android.os.Build.VERSION.SDK_INT >= 29
                                ? android.net.wifi.WifiManager.WIFI_MODE_FULL_LOW_LATENCY
                                : android.net.wifi.WifiManager.WIFI_MODE_FULL_HIGH_PERF;
                        wifiLock = wm.createWifiLock(mode, "wadhu:sms-gateway");
                        wifiLock.setReferenceCounted(false);
                        wifiLock.acquire();
                    }
                    if (multicastLock == null) {
                        // UDP broadcast discovery (:18767) still reaches the phone with the screen off.
                        multicastLock = wm.createMulticastLock("wadhu:sms-gateway-discover");
                        multicastLock.setReferenceCounted(false);
                        multicastLock.acquire();
                    }
                }
            } catch (Exception e) {
                Log.e("Makepad", "GatewayKeepAliveService locks failed", e);
            }
        }

        private void releaseLocks() {
            try {
                if (wakeLock != null && wakeLock.isHeld()) {
                    wakeLock.release();
                }
                if (wifiLock != null && wifiLock.isHeld()) {
                    wifiLock.release();
                }
                if (multicastLock != null && multicastLock.isHeld()) {
                    multicastLock.release();
                }
            } catch (Exception e) {
                Log.e("Makepad", "GatewayKeepAliveService release failed", e);
            }
            wakeLock = null;
            wifiLock = null;
            multicastLock = null;
        }
    }
    // wadhuSmsPieceEnds
