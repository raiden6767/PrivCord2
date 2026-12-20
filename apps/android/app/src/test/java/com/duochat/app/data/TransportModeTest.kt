package com.duochat.app.data

import org.junit.Assert.assertEquals
import org.junit.Test

class TransportModeTest {
    @Test
    fun internetAndLanPermissionsAreIndependent() {
        val expected = mapOf(
            TransportMode.AUTOMATIC to (true to true),
            TransportMode.BLUETOOTH_ONLY to (false to false),
            TransportMode.OFFLINE_ONLY to (false to true),
            TransportMode.INTERNET_ONLY to (true to false),
        )
        assertEquals(expected, TransportMode.entries.associateWith { it.allowsInternet to it.allowsLan })
    }
}
