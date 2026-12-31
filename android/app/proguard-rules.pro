# Mantener clases de serialización, Jackson y youtubedl-android
-keepattributes *Annotation*, Signature, InnerClasses, EnclosingMethod
-keep class com.yausername.** { *; }
-keep class com.fasterxml.jackson.** { *; }
-keep class kotlinx.serialization.** { *; }
-keep class com.copledot.monodrop.model.** { *; }
-keepclassmembers class * {
    kotlinx.serialization.KSerializer serializer(...);
}
-dontwarn com.yausername.**
-dontwarn com.fasterxml.jackson.**
