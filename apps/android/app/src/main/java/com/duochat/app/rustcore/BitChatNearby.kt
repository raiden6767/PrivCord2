package com.duochat.app.rustcore

import android.content.Context
import com.duochat.app.ble.AndroidMeshRadio
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.privcord_ffi.BitChatPublicMessage
import uniffi.privcord_ffi.BitChatSession

/** Foreground transport for BitChat public packets. All radio calls run on the main thread. */
internal class BitChatNearby(context: Context, private val session: BitChatSession, private val allowed: () -> Boolean) {
    private val links = LinkedHashMap<String, ULong>()
    private var nextLink = 0UL
    private var live = false
    private var announcement: ByteArray? = null
    private val radio = AndroidMeshRadio.bitChat(context, object : AndroidMeshRadio.BitChatListener {
        override fun onLinkUp(link: String) {
            if (!active()) return
            links[link] = ++nextLink
            sendAnnouncement(link)
        }

        override fun onLinkDown(link: String) {
            links.remove(link)?.let { session.closeBleLink(it) }
        }

        override fun onChunk(link: String, bytes: ByteArray): Boolean =
            active() && links[link]?.let { session.pushBleChunk(it, bytes) } == true
    }, ::active)

    private fun active() = live && allowed()

    private fun sendAnnouncement(link: String) {
        announcement?.let { radio.sendBitChat(link, it) }
    }

    fun start() {
        session.setEnabled(true)
        live = true
        radio.startBitChat()
    }

    fun stop() {
        live = false
        radio.stop()
        links.clear()
        announcement = null
        session.close()
    }

    suspend fun poll(): List<BitChatPublicMessage> {
        if (!active()) return emptyList()
        check(radio.bitChatRunning())
        val messages = withContext(Dispatchers.Default) { session.pollPublicMessages() }
        if (!active()) return emptyList()
        broadcast()
        return messages
    }

    fun send(text: String): Boolean {
        if (!active() || links.isEmpty()) return false
        session.sendPublicText(text)
        return broadcast()
    }

    private fun broadcast(): Boolean {
        var textQueued = false
        for (packet in session.drainPackets()) {
            // This sender emits v1. Strip optional wire padding to fit more
            // links' negotiated MTU. The signed packet itself is unchanged.
            val length = (packet[12].toUByte().toInt() shl 8) or packet[13].toUByte().toInt()
            val bytes = packet.copyOf(22 + length + 64)
            val isAnnouncement = packet[1] == 1.toByte()
            if (isAnnouncement) announcement = bytes
            for (link in links.keys) {
                if (radio.sendBitChat(link, bytes) && !isAnnouncement) textQueued = true
            }
        }
        return textQueued
    }
}
