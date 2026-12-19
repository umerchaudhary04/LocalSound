package com.localsound.localsound_app

import android.content.Context
import android.content.Intent
import android.net.wifi.WifiManager
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

class MainActivity : FlutterActivity() {

    private var multicastLock: WifiManager.MulticastLock? = null

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)

        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "com.localsound/lifecycle")
            .setMethodCallHandler { call, result ->
                when (call.method) {
                    "setForegroundEligible" -> {
                        val eligible = call.argument<Boolean>("eligible") ?: true
                        NativeControlBridge.setForegroundEligible(eligible)
                        result.success(null)
                    }
                    "setBackgroundState" -> {
                        val background = call.argument<Boolean>("background") ?: false
                        NativeControlBridge.setBackgroundState(background)
                        result.success(null)
                    }
                    "startForegroundPlayback" -> {
                        val alias = call.argument<String>("peerAlias") ?: "LocalSound PC"
                        val serviceIntent = Intent(this, MediaPlaybackService::class.java).apply {
                            action = MediaPlaybackService.ACTION_START_FOREGROUND
                            putExtra(MediaPlaybackService.EXTRA_PEER_ALIAS, alias)
                        }
                        startForegroundService(serviceIntent)
                        result.success(null)
                    }
                    "stopForegroundPlayback" -> {
                        val serviceIntent = Intent(this, MediaPlaybackService::class.java).apply {
                            action = MediaPlaybackService.ACTION_STOP
                        }
                        startService(serviceIntent)
                        result.success(null)
                    }
                    "setPaused" -> {
                        val paused = call.argument<Boolean>("paused") ?: false
                        val serviceIntent = Intent(this, MediaPlaybackService::class.java).apply {
                            action = if (paused) MediaPlaybackService.ACTION_PAUSE else MediaPlaybackService.ACTION_RESUME
                        }
                        startService(serviceIntent)
                        result.success(null)
                    }
                    "reportKeepaliveHeartbeat" -> {
                        val serviceIntent = Intent(this, MediaPlaybackService::class.java).apply {
                            action = MediaPlaybackService.ACTION_HEARTBEAT
                        }
                        startService(serviceIntent)
                        result.success(null)
                    }
                    "showIncomingRequestNotification" -> {
                        val alias = call.argument<String>("senderAlias") ?: "LocalSound PC"
                        MediaPlaybackService.showIncomingRequestNotification(this, alias)
                        result.success(null)
                    }
                    "acquireMulticastLock" -> {
                        val active = call.argument<Boolean>("active") ?: false
                        setMulticastDiscoveryLock(active)
                        result.success(null)
                    }
                    else -> result.notImplemented()
                }
            }
    }

    private fun setMulticastDiscoveryLock(active: Boolean) {
        if (active) {
            if (multicastLock == null) {
                val wifi = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
                multicastLock = wifi.createMulticastLock("localsound:multicast").apply {
                    setReferenceCounted(false)
                    acquire()
                }
            } else if (multicastLock?.isHeld == false) {
                multicastLock?.acquire()
            }
        } else {
            try {
                if (multicastLock?.isHeld == true) {
                    multicastLock?.release()
                }
            } finally {
                multicastLock = null
            }
        }
    }

    override fun onResume() {
        super.onResume()
        NativeControlBridge.setForegroundEligible(true)
        NativeControlBridge.setBackgroundState(false)
    }

    override fun onPause() {
        NativeControlBridge.setForegroundEligible(false)
        super.onPause()
    }

    override fun onDestroy() {
        setMulticastDiscoveryLock(false)
        super.onDestroy()
    }
}
