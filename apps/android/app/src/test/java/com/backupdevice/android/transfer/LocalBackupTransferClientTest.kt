package com.backupdevice.android.transfer

import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.nio.charset.StandardCharsets.UTF_8
import java.util.concurrent.LinkedBlockingQueue
import kotlin.concurrent.thread
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class LocalBackupTransferClientTest {
    @Test
    fun uploadsAndDownloadsBoundedRangesWithBearerAuthentication() {
        val token = "test-token-that-is-longer-than-thirty-two-bytes"
        TinyHttpServer().use { server ->
            val client = LocalBackupTransferClient("http://127.0.0.1:${server.port}", token)
            val uploadReply = client.uploadChunk("session-1", "phone/1", "chunk-1", 9, byteArrayOf(1, 2, 3))
            assertEquals("{\"accepted\":true}", uploadReply)
            val upload = server.takeRequest()
            assertEquals("Bearer $token", upload.authorization)
            assertEquals(
                "POST /api/v1/sessions/session-1/devices/phone%2F1/chunks/chunk-1?offset=9 HTTP/1.1",
                upload.requestLine,
            )
            assertArrayEquals(byteArrayOf(1, 2, 3), upload.body)

            val restored = client.downloadRange("snapshot-1", "DCIM/photo 1.bin", 3, 5)
            assertEquals(11, restored.fileSize)
            assertEquals("bytes 3-7/11", restored.contentRange)
            assertArrayEquals("lo wo".toByteArray(), restored.bytes)
            assertEquals(
                "GET /api/v1/snapshots/snapshot-1/files?path=DCIM%2Fphoto+1.bin&offset=3&maxBytes=5 HTTP/1.1",
                server.takeRequest().requestLine,
            )
        }
    }

    @Test
    fun rejectsNonLoopbackHostsAndOversizedChunksBeforeNetworkUse() {
        assertThrows(IllegalArgumentException::class.java) {
            LocalBackupTransferClient("http://192.168.1.20:7811", "a-token-that-is-more-than-thirty-two-bytes-long")
        }
        val client = LocalBackupTransferClient("http://127.0.0.1:7811", "a-token-that-is-more-than-thirty-two-bytes-long")
        assertThrows(IllegalArgumentException::class.java) {
            client.uploadChunk("session", "device", "chunk", 0, ByteArray(LocalBackupTransferClient.MAX_CHUNK_BYTES + 1))
        }
    }

    private data class CapturedRequest(
        val requestLine: String,
        val authorization: String?,
        val body: ByteArray,
    )

    @Test
    fun rejectsInconsistentRangeHeaders() {
        TinyHttpServer(responseRange = "bytes 4-8/11", requestCount = 1).use { server ->
            val client = LocalBackupTransferClient("http://127.0.0.1:${server.port}", "test-token-that-is-longer-than-thirty-two-bytes")
            assertThrows(java.io.IOException::class.java) {
                client.downloadRange("snapshot", "DCIM/file.bin", 3, 5)
            }
        }
    }

    private class TinyHttpServer(
        private val responseRange: String = "bytes 3-7/11",
        private val requestCount: Int = 2,
    ) : AutoCloseable {
        private val socket = ServerSocket(0, 4, InetAddress.getByName("127.0.0.1"))
        private val requests = LinkedBlockingQueue<CapturedRequest>()
        val port: Int = socket.localPort

        init {
            thread(isDaemon = true, name = "backup-transfer-test-server") {
                repeat(requestCount) {
                    socket.accept().use { client ->
                        val input = BufferedInputStream(client.getInputStream())
                        val requestLine = readLine(input)
                        val headers = mutableMapOf<String, String>()
                        while (true) {
                            val line = readLine(input)
                            if (line.isEmpty()) break
                            val splitAt = line.indexOf(':')
                            if (splitAt > 0) headers[line.substring(0, splitAt).lowercase()] = line.substring(splitAt + 1).trim()
                        }
                        val bodySize = headers["content-length"]?.toIntOrNull() ?: 0
                        val body = input.readNBytes(bodySize)
                        requests.put(CapturedRequest(requestLine, headers["authorization"], body))
                        val isGet = requestLine.startsWith("GET ")
                        val responseBody = if (isGet) "lo wo".toByteArray() else "{\"accepted\":true}".toByteArray()
                        val status = if (isGet) "206 Partial Content" else "200 OK"
                        val extraHeaders = if (isGet) "Content-Range: $responseRange\r\nX-Backup-File-Size: 11\r\n" else ""
                        val output = client.getOutputStream()
                        output.write(
                            ("HTTP/1.1 $status\r\n" +
                                "Content-Type: application/octet-stream\r\n" +
                                extraHeaders +
                                "Content-Length: ${responseBody.size}\r\n" +
                                "Connection: close\r\n\r\n").toByteArray(UTF_8),
                        )
                        output.write(responseBody)
                        output.flush()
                    }
                }
            }
        }

        fun takeRequest(): CapturedRequest = requests.take()

        override fun close() {
            socket.close()
        }

        private fun readLine(input: BufferedInputStream): String {
            val line = ByteArrayOutputStream()
            while (true) {
                val next = input.read()
                if (next < 0 || next == '\n'.code) break
                if (next != '\r'.code) line.write(next)
            }
            return line.toByteArray().toString(UTF_8)
        }
    }
}
