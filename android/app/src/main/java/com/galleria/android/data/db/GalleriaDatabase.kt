package com.galleria.android.data.db

import android.content.Context
import androidx.room.Dao
import androidx.room.Database
import androidx.room.Entity
import androidx.room.Index
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.PrimaryKey
import androidx.room.Query
import androidx.room.Room
import androidx.room.RoomDatabase
import kotlinx.coroutines.flow.Flow

@Entity(tableName = "photo_meta")
data class PhotoMetaEntity(
    @PrimaryKey val uri: String,
    val rating: Int = 0,
    val flag: String = "none",
    val isFavorite: Boolean = false,
    val developSettingsJson: String? = null,
    val updatedAt: Long = System.currentTimeMillis(),
)

@Entity(tableName = "albums")
data class AlbumEntity(
    @PrimaryKey(autoGenerate = true) val id: Long = 0L,
    val name: String,
    val coverUri: String? = null,
    val createdAt: Long = System.currentTimeMillis(),
)

@Entity(
    tableName = "album_photos",
    primaryKeys = ["albumId", "photoUri"],
    indices = [Index("albumId"), Index("photoUri")],
)
data class AlbumPhotoCrossRef(
    val albumId: Long,
    val photoUri: String,
    val addedAt: Long = System.currentTimeMillis(),
)

@Entity(tableName = "custom_presets")
data class CustomPresetEntity(
    @PrimaryKey val id: String,
    val name: String,
    val category: String = "Custom",
    val settingsJson: String,
    val createdAt: Long = System.currentTimeMillis(),
)

@Dao
interface PhotoMetaDao {
    @Query("SELECT * FROM photo_meta")
    fun observeAll(): Flow<List<PhotoMetaEntity>>

    @Query("SELECT * FROM photo_meta WHERE uri = :uri LIMIT 1")
    suspend fun getByUri(uri: String): PhotoMetaEntity?

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsert(entity: PhotoMetaEntity)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertAll(entities: List<PhotoMetaEntity>)
}

@Dao
interface AlbumDao {
    @Query("SELECT * FROM albums ORDER BY createdAt DESC")
    fun observeAlbums(): Flow<List<AlbumEntity>>

    @Query("SELECT photoUri FROM album_photos WHERE albumId = :albumId ORDER BY addedAt DESC")
    fun observeAlbumPhotoUris(albumId: Long): Flow<List<String>>

    @Query("SELECT * FROM album_photos")
    fun observeAllLinks(): Flow<List<AlbumPhotoCrossRef>>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun insertAlbum(album: AlbumEntity): Long

    @Query("DELETE FROM albums WHERE id = :albumId")
    suspend fun deleteAlbum(albumId: Long)

    @Query("DELETE FROM album_photos WHERE albumId = :albumId")
    suspend fun clearAlbumLinks(albumId: Long)

    @Insert(onConflict = OnConflictStrategy.IGNORE)
    suspend fun addPhotosToAlbum(links: List<AlbumPhotoCrossRef>)

    @Query("DELETE FROM album_photos WHERE albumId = :albumId AND photoUri = :photoUri")
    suspend fun removePhotoFromAlbum(albumId: Long, photoUri: String)
}

@Dao
interface CustomPresetDao {
    @Query("SELECT * FROM custom_presets ORDER BY createdAt DESC")
    fun observeAll(): Flow<List<CustomPresetEntity>>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsert(preset: CustomPresetEntity)

    @Query("DELETE FROM custom_presets WHERE id = :id")
    suspend fun delete(id: String)
}

@Database(
    entities = [
        PhotoMetaEntity::class,
        AlbumEntity::class,
        AlbumPhotoCrossRef::class,
        CustomPresetEntity::class,
    ],
    version = 1,
    exportSchema = false,
)
abstract class GalleriaDatabase : RoomDatabase() {
    abstract fun photoMetaDao(): PhotoMetaDao
    abstract fun albumDao(): AlbumDao
    abstract fun customPresetDao(): CustomPresetDao

    companion object {
        @Volatile
        private var instance: GalleriaDatabase? = null

        fun getInstance(context: Context): GalleriaDatabase =
            instance ?: synchronized(this) {
                instance ?: Room.databaseBuilder(
                    context.applicationContext,
                    GalleriaDatabase::class.java,
                    "galleria_expressive.db",
                ).build().also { instance = it }
            }
    }
}
