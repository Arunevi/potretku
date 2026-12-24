package site.potretku.app

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import site.potretku.ui.Access

object Permissions {
    fun wanted(): Array<String> = buildList {
        if (Build.VERSION.SDK_INT >= 33) {
            add(Manifest.permission.READ_MEDIA_IMAGES)
            add(Manifest.permission.READ_MEDIA_VIDEO)
        } else {
            add(Manifest.permission.READ_EXTERNAL_STORAGE)
        }
        if (Build.VERSION.SDK_INT >= 34) add(Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED)
        add(Manifest.permission.ACCESS_MEDIA_LOCATION)
    }.toTypedArray()

    private fun Context.has(p: String) = checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED

    fun access(c: Context): Access = when {
        Build.VERSION.SDK_INT < 33 -> if (c.has(Manifest.permission.READ_EXTERNAL_STORAGE)) Access.Full else Access.None
        c.has(Manifest.permission.READ_MEDIA_IMAGES) && c.has(Manifest.permission.READ_MEDIA_VIDEO) -> Access.Full
        c.has(Manifest.permission.READ_MEDIA_IMAGES) || c.has(Manifest.permission.READ_MEDIA_VIDEO) -> Access.Partial
        Build.VERSION.SDK_INT >= 34 && c.has(Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED) -> Access.Partial
        else -> Access.None
    }

    fun canRead(c: Context) = access(c) != Access.None
    fun location(c: Context) = c.has(Manifest.permission.ACCESS_MEDIA_LOCATION)
}
