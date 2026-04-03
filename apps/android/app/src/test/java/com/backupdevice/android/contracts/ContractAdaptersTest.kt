package com.backupdevice.android.contracts

import com.backupdevice.contract.v1.BackupScopeKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ContractAdaptersTest {

    @Test
    fun scopeStorageIdsRoundTripAndSupportLegacyNames() {
        val canonicalId = ContractAdapters.scopeStorageId(BackupScopeKind.BACKUP_SCOPE_KIND_PHOTOS)

        assertEquals(
            BackupScopeKind.BACKUP_SCOPE_KIND_PHOTOS,
            ContractAdapters.scopeKindFromStoredValue(canonicalId),
        )
        assertEquals(
            BackupScopeKind.BACKUP_SCOPE_KIND_DOCUMENTS,
            ContractAdapters.scopeKindFromStoredValue(BackupScopeKind.BACKUP_SCOPE_KIND_DOCUMENTS.name),
        )
        assertNull(ContractAdapters.scopeKindFromStoredValue("-99"))
        assertNull(ContractAdapters.scopeKindFromStoredValue("not-a-scope"))
    }

    @Test
    fun permissionHelpersFollowCanonicalScopeMetadata() {
        assertTrue(
            ContractAdapters.requiresMediaPermission(
                setOf(BackupScopeKind.BACKUP_SCOPE_KIND_PHOTOS),
            ),
        )
        assertFalse(
            ContractAdapters.requiresDocumentPicker(
                setOf(BackupScopeKind.BACKUP_SCOPE_KIND_PHOTOS),
            ),
        )
        assertTrue(
            ContractAdapters.requiresDocumentPicker(
                setOf(BackupScopeKind.BACKUP_SCOPE_KIND_DOCUMENTS),
            ),
        )
        assertTrue(
            ContractAdapters.requiresAllFilesAccess(
                setOf(BackupScopeKind.BACKUP_SCOPE_KIND_ALL_SHARED_STORAGE),
            ),
        )
    }
}
