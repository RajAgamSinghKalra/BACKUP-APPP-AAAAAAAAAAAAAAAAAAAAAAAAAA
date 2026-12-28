package com.backupdevice.android.transfer

import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

data class RestoredRange(
    val fileSize: Long,
    val contentRange: String,
    val bytes: ByteArray,
)

/** HTTP data-plane client for a loopback Backup Device service. */
class LocalBackupTransferClient(
    baseUrl: String,
    private val bearerToken: String,
    private val connectionFactory: (URL) -> HttpURLConnection = { it.openConnection() as HttpURLConnection },
) {
    private val baseUrl = baseUrl.trimEnd('/')

    init {
        val parsedBaseUrl = URL(this.baseUrl)
        require(
            parsedBaseUrl.protocol == "http" &&
                parsedBaseUrl.host in setOf("127.0.0.1", "10.0.2.2") &&
                parsedBaseUrl.port in 1..65535 && parsedBaseUrl.userInfo == null &&
                parsedBaseUrl.path.isEmpty() && parsedBaseUrl.query == null && parsedBaseUrl.ref == null,
        ) {
            "Use a loopback or Android emulator host URL for the local transfer service."
        }
        require(bearerToken.toByteArray(Charsets.UTF_8).size >= 32) {
            "The local service token must contain at least 32 UTF-8 bytes."
        }
    }

    fun createSession(requestJson: String): String = request(
        method = "POST",
        path = "/api/v1/sessions",
        contentType = "application/json",
        body = requestJson.toByteArray(Charsets.UTF_8),
        expectedStatus = HttpURLConnection.HTTP_CREATED,
    ).toString(Charsets.UTF_8)

    fun uploadChunk(
        sessionId: String,
        deviceId: String,
        chunkId: String,
        offset: Long,
        payload: ByteArray,
    ): String {
        require(payload.isNotEmpty() && payload.size <= MAX_CHUNK_BYTES) {
            "Chunk payload must contain 1 to $MAX_CHUNK_BYTES bytes."
        }
        require(offset >= 0) { "Chunk offset cannot be negative." }
        return request(
            method = "POST",
            path = "/api/v1/sessions/${segment(sessionId)}/devices/${segment(deviceId)}/chunks/${segment(chunkId)}?offset=$offset",
            contentType = "application/octet-stream",
            body = payload,
            expectedStatus = HttpURLConnection.HTTP_OK,
        ).toString(Charsets.UTF_8)
    }

    fun commitSnapshot(sessionId: String, manifestJson: String): String = request(
        method = "POST",
        path = "/api/v1/sessions/${segment(sessionId)}/snapshots",
        contentType = "application/json",
        body = manifestJson.toByteArray(Charsets.UTF_8),
        expectedStatus = HttpURLConnection.HTTP_CREATED,
    ).toString(Charsets.UTF_8)

    fun downloadRange(
        snapshotId: String,
        relativePath: String,
        offset: Long,
        maxBytes: Int,
    ): RestoredRange {
        require(offset >= 0) { "Range offset cannot be negative." }
        require(maxBytes in 1..MAX_CHUNK_BYTES) { "Range size must be 1 to $MAX_CHUNK_BYTES bytes." }
        val path = "/api/v1/snapshots/${segment(snapshotId)}/files" +
            "?path=${query(relativePath)}&offset=$offset&maxBytes=$maxBytes"
        val url = URL(baseUrl + path)
        val connection = connectionFactory(url)
        try {
            configure(connection, "GET", null)
            val status = connection.responseCode
            if (status != HttpURLConnection.HTTP_PARTIAL) {
                throw responseError(connection, status)
            }
            val contentRange = connection.getHeaderField("Content-Range")
                ?: throw IOException("Restore response did not include Content-Range.")
            val totalSize = connection.getHeaderField("X-Backup-File-Size")?.toLongOrNull()
                ?: throw IOException("Restore response did not include a valid file size.")
            val bytes = connection.inputStream.use { readBounded(it, maxBytes + 1) }
            if (bytes.size > maxBytes) throw IOException("Restore response exceeded the requested range size.")
            if (totalSize < 0 || offset > totalSize || bytes.size.toLong() > totalSize - offset) {
                throw IOException("Restore response has inconsistent file size.")
            }
            val expectedRange = if (totalSize == 0L && offset == 0L && bytes.isEmpty()) {
                "bytes */0"
            } else {
                if (bytes.isEmpty()) throw IOException("Restore response was unexpectedly empty.")
                "bytes $offset-${offset + bytes.size - 1}/$totalSize"
            }
            if (contentRange != expectedRange) throw IOException("Restore response range does not match request.")
            return RestoredRange(totalSize, contentRange, bytes)
        } finally {
            connection.disconnect()
        }
    }

    private fun request(
        method: String,
        path: String,
        contentType: String,
        body: ByteArray,
        expectedStatus: Int,
    ): ByteArray {
        require(body.size <= MAX_CHUNK_BYTES) { "Request exceeds the service limit." }
        val connection = connectionFactory(URL(baseUrl + path))
        try {
            configure(connection, method, contentType)
            connection.doOutput = true
            connection.setFixedLengthStreamingMode(body.size)
            connection.outputStream.use { it.write(body) }
            val status = connection.responseCode
            if (status != expectedStatus) throw responseError(connection, status)
            return connection.inputStream.use { readBounded(it, MAX_RESPONSE_BYTES + 1) }.also {
                if (it.size > MAX_RESPONSE_BYTES) throw IOException("Service response exceeded the limit.")
            }
        } finally {
            connection.disconnect()
        }
    }

    private fun configure(connection: HttpURLConnection, method: String, contentType: String?) {
        connection.requestMethod = method
        connection.connectTimeout = CONNECT_TIMEOUT_MS
        connection.readTimeout = READ_TIMEOUT_MS
        connection.instanceFollowRedirects = false
        connection.setRequestProperty("Authorization", "Bearer $bearerToken")
        if (contentType != null) connection.setRequestProperty("Content-Type", contentType)
        connection.setRequestProperty("Accept", "application/json, application/octet-stream")
    }

    private fun responseError(connection: HttpURLConnection, status: Int): IOException {
        val detail = runCatching {
            connection.errorStream?.use { readBounded(it, MAX_ERROR_BYTES).toString(Charsets.UTF_8) }
        }.getOrNull().orEmpty()
        return IOException("Backup service returned HTTP $status${if (detail.isBlank()) "" else ": $detail"}")
    }

    private fun segment(value: String): String = query(value).replace("+", "%20")

    private fun query(value: String): String = URLEncoder.encode(value, "UTF-8")

    private fun readBounded(input: InputStream, limit: Int): ByteArray {
        val output = java.io.ByteArrayOutputStream(minOf(limit, 8 * 1024))
        val buffer = ByteArray(8 * 1024)
        while (true) {
            val remaining = limit - output.size()
            if (remaining <= 0) break
            val count = input.read(buffer, 0, minOf(buffer.size, remaining))
            if (count < 0) break
            output.write(buffer, 0, count)
        }
        return output.toByteArray()
    }

    companion object {
        const val MAX_CHUNK_BYTES = 4 * 1024 * 1024
        private const val MAX_RESPONSE_BYTES = MAX_CHUNK_BYTES
        private const val MAX_ERROR_BYTES = 8 * 1024
        private const val CONNECT_TIMEOUT_MS = 5_000
        private const val READ_TIMEOUT_MS = 15_000
    }
}
