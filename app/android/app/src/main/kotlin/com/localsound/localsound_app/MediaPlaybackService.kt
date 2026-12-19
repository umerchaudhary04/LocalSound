package com.localsound.localsound_app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.support.v4.media.MediaMetadataCompat
import android.support.v4.media.session.MediaSessionCompat
import android.support.v4.media.session.PlaybackStateCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.media.app.NotificationCompat.MediaStyle

/// Android 14–17 Option A `mediaPlayback` Foreground Service.
///
/// Locked architectural invariants:
/// - #4: Never launched from a background LAN HTTP handler. Only started in a foreground-eligible
///   context or when the user explicitly taps Accept on the incoming-stream notification.
/// - #5: Uses PII-free `PARTIAL_WAKE_LOCK` tag `"localsound:audio_stream"` released strictly via
///   `try-finally` / `onDestroy()` and governed by a `30 s` inactivity watchdog (never a 2 h cap).
/// - #10: `MediaSessionCompat.Callback` dispatches direct JNI `pauseStream` / `stopStream` calls.
class MediaPlaybackService : Service() {

    companion object {
        const val NOTIF_ID = 4201
        const val INCOMING_NOTIF_ID = 4202
        const val CHANNEL_PLAYBACK = "localsound_playback"
        const val CHANNEL_INCOMING = "localsound_incoming"

        const val ACTION_START_FOREGROUND = "com.localsound.action.START_FOREGROUND"
        const val ACTION_PAUSE = "com.localsound.action.PAUSE"
        const val ACTION_RESUME = "com.localsound.action.RESUME"
        const val ACTION_STOP = "com.localsound.action.STOP"
        const val ACTION_HEARTBEAT = "com.localsound.action.HEARTBEAT"
        const val ACTION_DECLINE_INCOMING = "com.localsound.action.DECLINE_INCOMING"
        const val EXTRA_PEER_ALIAS = "peer_alias"

        private const val WAKE_LOCK_TAG = "localsound:audio_stream"
        private const val INACTIVITY_WATCHDOG_MS = 30_000L

        fun ensureChannels(context: Context) {
            val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            if (manager.getNotificationChannel(CHANNEL_PLAYBACK) == null) {
                manager.createNotificationChannel(
                    NotificationChannel(
                        CHANNEL_PLAYBACK,
                        "LocalSound Audio Playout",
                        NotificationManager.IMPORTANCE_LOW,
                    ).apply {
                        description = "Active Wi-Fi LAN audio receiver status"
                        setShowBadge(false)
                    }
                )
            }
            if (manager.getNotificationChannel(CHANNEL_INCOMING) == null) {
                manager.createNotificationChannel(
                    NotificationChannel(
                        CHANNEL_INCOMING,
                        "Incoming Stream Requests",
                        NotificationManager.IMPORTANCE_HIGH,
                    ).apply {
                        description = "Prompt to accept incoming PC audio while app is backgrounded"
                    }
                )
            }
        }

        fun showIncomingRequestNotification(context: Context, senderAlias: String) {
            ensureChannels(context)
            val acceptIntent = Intent(context, MediaPlaybackService::class.java).apply {
                action = ACTION_START_FOREGROUND
                putExtra(EXTRA_PEER_ALIAS, senderAlias)
            }
            val acceptPending = PendingIntent.getForegroundService(
                context,
                101,
                acceptIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )

            val declineIntent = Intent(context, IncomingActionReceiver::class.java).apply {
                action = ACTION_DECLINE_INCOMING
            }
            val declinePending = PendingIntent.getBroadcast(
                context,
                102,
                declineIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )

            val notification = NotificationCompat.Builder(context, CHANNEL_INCOMING)
                .setSmallIcon(android.R.drawable.stat_sys_headset)
                .setContentTitle("Incoming audio from $senderAlias")
                .setContentText("Tap Accept to start LAN audio playback")
                .setPriority(NotificationCompat.PRIORITY_HIGH)
                .setCategory(NotificationCompat.CATEGORY_CALL)
                .setAutoCancel(true)
                .addAction(android.R.drawable.ic_media_play, "Accept", acceptPending)
                .addAction(android.R.drawable.ic_menu_close_clear_cancel, "Decline", declinePending)
                .build()

            val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            manager.notify(INCOMING_NOTIF_ID, notification)
        }
    }

    private lateinit var mediaSession: MediaSessionCompat
    private var wakeLock: PowerManager.WakeLock? = null
    private var wifiLowLatencyLock: WifiManager.WifiLock? = null
    private var screenReceiver: BroadcastReceiver? = null
    private val watchdogHandler = Handler(Looper.getMainLooper())
    private var peerAlias: String = "LocalSound PC"
    private var isPaused: Boolean = false

    private val inactivityRunnable = Runnable {
        // 30 s inactivity / dead-peer watchdog expired — tear down wake lock & FGS cleanly.
        stopPlaybackAndService()
    }

    override fun onCreate() {
        super.onCreate()
        ensureChannels(this)
        initMediaSession()
        registerScreenStateReceiver()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_START_FOREGROUND -> {
                peerAlias = intent.getStringExtra(EXTRA_PEER_ALIAS) ?: "LocalSound PC"
                isPaused = false
                cancelIncomingNotification()
                NativeControlBridge.setForegroundEligible(true)
                promoteToForeground()
                acquireStreamLocks()
                resetInactivityWatchdog()
                updateMediaSessionPlaybackState(PlaybackStateCompat.STATE_PLAYING)
            }
            ACTION_PAUSE -> {
                isPaused = true
                NativeControlBridge.pauseStream(true)
                updateMediaSessionPlaybackState(PlaybackStateCompat.STATE_PAUSED)
                refreshPlaybackNotification()
                resetInactivityWatchdog()
            }
            ACTION_RESUME -> {
                isPaused = false
                NativeControlBridge.pauseStream(false)
                updateMediaSessionPlaybackState(PlaybackStateCompat.STATE_PLAYING)
                refreshPlaybackNotification()
                resetInactivityWatchdog()
            }
            ACTION_HEARTBEAT -> {
                resetInactivityWatchdog()
            }
            ACTION_STOP -> {
                stopPlaybackAndService()
            }
        }
        return START_NOT_STICKY
    }

    private fun promoteToForeground() {
        val notification = buildPlaybackNotification()
        ServiceCompat.startForeground(
            this,
            NOTIF_ID,
            notification,
            ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK,
        )
    }

    private fun initMediaSession() {
        mediaSession = MediaSessionCompat(this, "LocalSoundMediaSession").apply {
            setCallback(object : MediaSessionCompat.Callback() {
                override fun onPlay() {
                    isPaused = false
                    NativeControlBridge.pauseStream(false)
                    updateMediaSessionPlaybackState(PlaybackStateCompat.STATE_PLAYING)
                    refreshPlaybackNotification()
                    resetInactivityWatchdog()
                }

                override fun onPause() {
                    isPaused = true
                    NativeControlBridge.pauseStream(true)
                    updateMediaSessionPlaybackState(PlaybackStateCompat.STATE_PAUSED)
                    refreshPlaybackNotification()
                    resetInactivityWatchdog()
                }

                override fun onStop() {
                    stopPlaybackAndService()
                }
            })
            isActive = true
        }
    }

    private fun updateMediaSessionPlaybackState(state: Int) {
        val actions = PlaybackStateCompat.ACTION_PLAY or
            PlaybackStateCompat.ACTION_PAUSE or
            PlaybackStateCompat.ACTION_PLAY_PAUSE or
            PlaybackStateCompat.ACTION_STOP
        mediaSession.setPlaybackState(
            PlaybackStateCompat.Builder()
                .setActions(actions)
                .setState(state, PlaybackStateCompat.PLAYBACK_POSITION_UNKNOWN, 1.0f)
                .build()
        )
        mediaSession.setMetadata(
            MediaMetadataCompat.Builder()
                .putString(MediaMetadataCompat.METADATA_KEY_TITLE, "LAN Audio Receiver")
                .putString(MediaMetadataCompat.METADATA_KEY_ARTIST, peerAlias)
                .build()
        )
    }

    private fun buildPlaybackNotification(): Notification {
        val toggleAction = if (isPaused) ACTION_RESUME else ACTION_PAUSE
        val toggleTitle = if (isPaused) "Resume" else "Pause"
        val toggleIcon = if (isPaused) android.R.drawable.ic_media_play else android.R.drawable.ic_media_pause

        val togglePending = PendingIntent.getService(
            this,
            201,
            Intent(this, MediaPlaybackService::class.java).apply { action = toggleAction },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val stopPending = PendingIntent.getService(
            this,
            202,
            Intent(this, MediaPlaybackService::class.java).apply { action = ACTION_STOP },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val contentIntent = PendingIntent.getActivity(
            this,
            203,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        return NotificationCompat.Builder(this, CHANNEL_PLAYBACK)
            .setSmallIcon(android.R.drawable.stat_sys_headset)
            .setContentTitle("LocalSound — $peerAlias")
            .setContentText(if (isPaused) "Audio Paused" else "Streaming lossless-fed LAN audio")
            .setContentIntent(contentIntent)
            .setOngoing(true)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .addAction(toggleIcon, toggleTitle, togglePending)
            .addAction(android.R.drawable.ic_menu_close_clear_cancel, "Disconnect", stopPending)
            .setStyle(
                MediaStyle()
                    .setMediaSession(mediaSession.sessionToken)
                    .setShowActionsInCompactView(0, 1)
            )
            .build()
    }

    private fun refreshPlaybackNotification() {
        val manager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        manager.notify(NOTIF_ID, buildPlaybackNotification())
    }

    private fun cancelIncomingNotification() {
        val manager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        manager.cancel(INCOMING_NOTIF_ID)
    }

    private fun acquireStreamLocks() {
        if (wakeLock == null) {
            val power = getSystemService(Context.POWER_SERVICE) as PowerManager
            wakeLock = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, WAKE_LOCK_TAG).apply {
                setReferenceCounted(false)
                acquire()
            }
        }
        acquireWifiLowLatencyIfScreenOn()
    }

    private fun acquireWifiLowLatencyIfScreenOn() {
        val power = getSystemService(Context.POWER_SERVICE) as PowerManager
        if (!power.isInteractive) {
            NativeControlBridge.setBackgroundState(true)
            return
        }
        NativeControlBridge.setBackgroundState(false)
        if (wifiLowLatencyLock == null) {
            val wifi = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
            val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                WifiManager.WIFI_MODE_FULL_LOW_LATENCY
            } else {
                @Suppress("DEPRECATION")
                WifiManager.WIFI_MODE_FULL_HIGH_PERF
            }
            wifiLowLatencyLock = wifi.createWifiLock(mode, WAKE_LOCK_TAG).apply {
                setReferenceCounted(false)
                acquire()
            }
        }
    }

    private fun releaseWifiLowLatencyLock() {
        try {
            if (wifiLowLatencyLock?.isHeld == true) {
                wifiLowLatencyLock?.release()
            }
        } finally {
            wifiLowLatencyLock = null
        }
    }

    private fun releaseAllStreamLocks() {
        try {
            if (wakeLock?.isHeld == true) {
                wakeLock?.release()
            }
        } finally {
            wakeLock = null
            releaseWifiLowLatencyLock()
        }
    }

    private fun registerScreenStateReceiver() {
        val filter = IntentFilter().apply {
            addAction(Intent.ACTION_SCREEN_OFF)
            addAction(Intent.ACTION_SCREEN_ON)
        }
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context?, intent: Intent?) {
                when (intent?.action) {
                    Intent.ACTION_SCREEN_OFF -> {
                        NativeControlBridge.setBackgroundState(true)
                        releaseWifiLowLatencyLock()
                    }
                    Intent.ACTION_SCREEN_ON -> {
                        acquireWifiLowLatencyIfScreenOn()
                    }
                }
            }
        }
        screenReceiver = receiver
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            registerReceiver(receiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            registerReceiver(receiver, filter)
        }
    }

    private fun resetInactivityWatchdog() {
        watchdogHandler.removeCallbacks(inactivityRunnable)
        watchdogHandler.postDelayed(inactivityRunnable, INACTIVITY_WATCHDOG_MS)
    }

    private fun stopPlaybackAndService() {
        watchdogHandler.removeCallbacks(inactivityRunnable)
        try {
            NativeControlBridge.stopStream()
            mediaSession.isActive = false
        } finally {
            releaseAllStreamLocks()
            ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
            stopSelf()
        }
    }

    override fun onDestroy() {
        watchdogHandler.removeCallbacks(inactivityRunnable)
        try {
            screenReceiver?.let { unregisterReceiver(it) }
            screenReceiver = null
            if (::mediaSession.isInitialized) {
                mediaSession.release()
            }
        } finally {
            releaseAllStreamLocks()
            super.onDestroy()
        }
    }
}

class IncomingActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == MediaPlaybackService.ACTION_DECLINE_INCOMING) {
            val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            manager.cancel(MediaPlaybackService.INCOMING_NOTIF_ID)
            NativeControlBridge.stopStream()
        }
    }
}
