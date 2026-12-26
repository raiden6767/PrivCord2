package com.duochat.app.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.currentStateAsState
import com.duochat.app.ble.AndroidBleEnvironment
import com.duochat.app.ble.BleAvailability
import com.duochat.app.ble.BlePermissions
import com.duochat.app.rustcore.BitChatKeyStore
import com.duochat.app.rustcore.BitChatNearby
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import uniffi.privcord_ffi.BitChatPublicMessage

/** Requires a fresh opt-in every time the foreground room opens. */
@Composable
internal fun BitChatDialog(
    allowed: () -> Boolean,
    restriction: String?,
    onOpenSettings: () -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val lifecycleState by lifecycle.currentStateAsState()
    val currentAllowed by rememberUpdatedState(allowed)
    var join by remember { mutableStateOf(false) }
    var room by remember { mutableStateOf<BitChatNearby?>(null) }
    var messages by remember { mutableStateOf(emptyList<BitChatPublicMessage>()) }
    var draft by remember { mutableStateOf("") }
    var status by remember { mutableStateOf<String?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val visible = lifecycleState.isAtLeast(Lifecycle.State.STARTED)
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        if (!BlePermissions.granted(context)) error = "Allow nearby devices to use BitChat."
    }
    LaunchedEffect(visible, allowed()) {
        if (!visible || !currentAllowed()) join = false
    }
    LaunchedEffect(join, visible, allowed()) {
        if (!join || !visible || !currentAllowed()) return@LaunchedEffect
        var opened: BitChatNearby? = null
        try {
            // Retain ownership through cancellation so the sealed native
            // session always closes, including when the screen leaves mid-open.
            withContext(NonCancellable + Dispatchers.IO) {
                val session = BitChatKeyStore.open(context.applicationContext, "PrivCord")
                opened = BitChatNearby(context.applicationContext, session) {
                    currentAllowed() && lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)
                }
            }
            val nearby = checkNotNull(opened)
            if (!currentAllowed() || !lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) return@LaunchedEffect
            nearby.start()
            room = nearby
            while (true) {
                val received = nearby.poll()
                if (received.isNotEmpty()) {
                    messages = (messages + received).distinctBy { it.id }.takeLast(100)
                }
                delay(200)
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            error = "BitChat could not run. Check Bluetooth and try again."
            join = false
        } finally {
            room = null
            opened?.stop()
            messages = emptyList()
            draft = ""
            status = null
        }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Nearby BitChat") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text("Nearby BitChat users can read these public messages. For a private one-to-one chat, use the BitChat app on both phones.")
                restriction?.let { Text(it, color = MaterialTheme.colorScheme.onSurfaceVariant) }
                if (join && room == null) Text("Starting Bluetooth…")
                if (room != null) {
                    if (messages.isEmpty()) Text("Waiting for nearby public messages.", color = MaterialTheme.colorScheme.onSurfaceVariant)
                    LazyColumn(Modifier.heightIn(max = 220.dp), reverseLayout = true, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(messages.asReversed(), key = { it.id }) { message ->
                            Column {
                                Text(message.sender, style = MaterialTheme.typography.labelSmall)
                                Text(message.text)
                            }
                        }
                    }
                    DuoTextField(
                        value = draft,
                        onValueChange = {
                            if (it.encodeToByteArray().size <= 99) {
                                draft = it
                                error = null
                            } else {
                                error = "Public messages are limited to 99 bytes."
                            }
                        },
                        label = { Text("Public message") },
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                    )
                }
                status?.let { Text(it, color = MaterialTheme.colorScheme.onSurfaceVariant) }
                error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
            }
        },
        confirmButton = {
            if (restriction != null) {
                TextButton(onClick = onOpenSettings) { Text("Open settings") }
            } else if (room == null) {
                TextButton(enabled = !join && visible && currentAllowed(), onClick = {
                    status = null
                    error = null
                    when (AndroidBleEnvironment(context).availability()) {
                        BleAvailability.NEEDS_PERMISSION -> permission.launch(BlePermissions.required())
                        BleAvailability.ADAPTER_OFF -> error = "Turn on Bluetooth to join BitChat."
                        BleAvailability.UNSUPPORTED -> error = "This device does not support Bluetooth LE."
                        BleAvailability.READY -> join = true
                    }
                }) { Text("Join nearby room") }
            } else {
                TextButton(enabled = draft.isNotBlank(), onClick = {
                    val result = runCatching { room?.send(draft) == true }.getOrDefault(false)
                    status = if (result) "Queued for nearby devices." else null
                    error = if (result) null else "No nearby device could accept this message."
                    if (result) draft = ""
                }) { Text("Send publicly") }
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Close") } },
    )
}
