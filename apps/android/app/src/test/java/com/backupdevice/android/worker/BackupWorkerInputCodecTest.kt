package com.backupdevice.android.worker

import com.backupdevice.android.contracts.ContractAdapters
import com.backupdevice.android.contracts.IdlePolicyPreset
import com.backupdevice.contract.v1.BackupScopeKind
import org.junit.Assert.assertEquals
import org.junit.Test

class BackupWorkerInputCodecTest {

    @Test
    fun workPayloadRoundTripsCanonicalScopeIdsAndIdlePolicyFields() {
        val scopes = setOf(
            BackupScopeKind.BACKUP_SCOPE_KIND_PHOTOS,
            BackupScopeKind.BACKUP_SCOPE_KIND_CUSTOM_FOLDERS,
        )
        val policy = ContractAdapters.buildIdlePolicy(
            preset = IdlePolicyPreset.WHEN_CHARGING,
            requireUnmeteredNetwork = true,
            enhancedUsageAccess = true,
        )

        val payload = BackupWorkerInputCodec.fromData(
            BackupWorkerInputCodec.toData(scopes, policy),
        )

        assertEquals(scopes, payload.scopes)
        assertEquals(policy, payload.idlePolicy)
    }
}
