# Keep JNI bridge methods called from/into libgalleria_android.so
-keep class com.galleria.android.engine.NativeLightCraftBridge {
    native <methods>;
    public static *;
}

# Keep kotlinx.serialization generated serializers & LightCraft JSON models
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.AnnotationsKt
-keepclassmembers class kotlinx.serialization.json.** {
    *** Companion;
}
-keepclasseswithmembers class kotlinx.serialization.json.** {
    kotlinx.serialization.KSerializer serializer(...);
}
-keep,includedescriptorclasses class com.galleria.android.data.model.**$$serializer { *; }
-keepclassmembers class com.galleria.android.data.model.** {
    *** Companion;
}
-keepclasseswithmembers class com.galleria.android.data.model.** {
    kotlinx.serialization.KSerializer serializer(...);
}
-keep,includedescriptorclasses class com.galleria.android.data.sync.**$$serializer { *; }
-keepclassmembers class com.galleria.android.data.sync.** {
    *** Companion;
}
-keepclasseswithmembers class com.galleria.android.data.sync.** {
    kotlinx.serialization.KSerializer serializer(...);
}
-keep,includedescriptorclasses class com.galleria.android.data.update.**$$serializer { *; }
-keepclassmembers class com.galleria.android.data.update.** {
    *** Companion;
}
-keepclasseswithmembers class com.galleria.android.data.update.** {
    kotlinx.serialization.KSerializer serializer(...);
}

# Keep ZXing QR code reader classes in minified release builds
-keep class com.google.zxing.qrcode.** { *; }
-dontwarn com.google.zxing.**

# Keep ONNX Runtime JNI bridge classes in minified release builds
-keep class ai.onnxruntime.** { *; }
-dontwarn ai.onnxruntime.**

# Strip verbose debug logs in release builds
-assumenosideeffects class android.util.Log {
    public static int d(...);
    public static int v(...);
    public static int i(...);
}
