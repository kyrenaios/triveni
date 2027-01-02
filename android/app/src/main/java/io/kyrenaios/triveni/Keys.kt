package io.kyrenaios.triveni

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import io.kyrenaios.triveni.core.Service
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Made in the phone's keystore, which never lets it out. */
private fun keystoreKey(): SecretKey {
    val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
    (store.getKey("ai", null) as? SecretKey)?.let { return it }
    val spec = KeyGenParameterSpec.Builder("ai", KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
        .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build()
    return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply { init(spec) }.generateKey()
}

/** The reader's keys to AI services, encrypted, in a folder that is not backed up. */
class Keys(private val folder: File) {
    /** Tests have no keystore. */
    var lock: () -> SecretKey = ::keystoreKey

    private fun file(of: Service) = File(folder, "key-${of.name.lowercase()}")

    fun has(of: Service) = file(of).exists()

    fun get(of: Service): String? = runCatching {
        val all = file(of).readBytes()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, lock(), GCMParameterSpec(128, all, 0, 12)) }
        String(cipher.doFinal(all, 12, all.size - 12))
    }.getOrNull()

    fun put(of: Service, key: String) {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, lock()) }
        check(cipher.iv.size == 12)
        file(of).writeBytes(cipher.iv + cipher.doFinal(key.toByteArray()))
    }

    fun forget(of: Service) { file(of).delete() }
}
