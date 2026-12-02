pluginManagement {
    repositories {
        gradlePluginPortal()
        google { url = uri("https://dl-ssl.google.com/android/maven2/") }
        mavenCentral()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google { url = uri("https://dl-ssl.google.com/android/maven2/") }
        mavenCentral()
    }
}

rootProject.name = "cedinia"
include(":app")
