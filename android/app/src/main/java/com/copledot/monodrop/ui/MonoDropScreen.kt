package com.copledot.monodrop.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.List
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.SystemUpdate
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.copledot.monodrop.BuildConfig
import com.copledot.monodrop.engine.DownloadEngine
import com.copledot.monodrop.i18n.SUPPORTED_LANGS
import com.copledot.monodrop.i18n.UiStrings
import com.copledot.monodrop.i18n.stringsFor
import com.copledot.monodrop.model.DownloadJob
import com.copledot.monodrop.model.JobFilter
import com.copledot.monodrop.model.JobStatus
import com.copledot.monodrop.model.Preset
import com.copledot.monodrop.model.UpdateState
import com.copledot.monodrop.model.UrlUtils
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.io.File

@Composable
fun MonoDropScreen(
    engine: DownloadEngine,
    sharedUrl: String?,
    onConsumedSharedUrl: () -> Unit,
    onPickCookiesFile: () -> Unit,
    onPickOutputFolder: () -> Unit,
    onOpenMediaUri: (String) -> Unit,
    onOpenUrl: (String) -> Unit
) {
    val settings by engine.settings.collectAsState()
    val jobs by engine.jobs.collectAsState()
    val engineReady by engine.engineReady.collectAsState()
    val updatingEngine by engine.updatingEngine.collectAsState()
    val updateState by engine.updateState.collectAsState()
    val t = stringsFor(settings.langCode)

    val snackbarHostState = remember { SnackbarHostState() }
    val uiScope = rememberCoroutineScope()
    val clipboard = LocalClipboardManager.current

    var showSplash by remember { mutableStateOf(true) }
    var selectedTab by remember { mutableIntStateOf(0) }
    var urlInput by remember { mutableStateOf("") }
    var batchMode by remember { mutableStateOf(false) }
    var isAudio by remember { mutableStateOf(false) }
    var videoNoAudio by remember { mutableStateOf(false) }
    var videoQuality by remember { mutableStateOf("best") }
    var videoFormat by remember { mutableStateOf("mp4") }
    var audioFormat by remember { mutableStateOf("mp3") }
    var audioQuality by remember { mutableStateOf("0") }
    var allowPlaylist by remember { mutableStateOf(false) }
    var embedSubs by remember { mutableStateOf(false) }
    var showAdvanced by remember { mutableStateOf(false) }
    var justAdded by remember { mutableStateOf(false) }

    var jobFilter by remember { mutableStateOf(JobFilter.ALL) }
    var jobSearch by remember { mutableStateOf("") }

    LaunchedEffect(Unit) {
        delay(1000L)
        showSplash = false
    }

    LaunchedEffect(justAdded) {
        if (justAdded) {
            delay(1100L)
            justAdded = false
        }
    }

    LaunchedEffect(sharedUrl) {
        if (!sharedUrl.isNullOrBlank()) {
            val urls = UrlUtils.extractUrls(sharedUrl)
            if (urls.size > 1) {
                batchMode = true
                urlInput = urls.joinToString("\n")
            } else if (urls.size == 1) {
                batchMode = false
                urlInput = urls.first()
            }
            selectedTab = 0
            onConsumedSharedUrl()
        }
    }

    MonoDropTheme(darkTheme = settings.darkMode) {
        val cs = MaterialTheme.colorScheme
        val animBg by animateColorAsState(cs.background, tween(320), label = "bg_fade")
        val animSurface by animateColorAsState(cs.surface, tween(320), label = "surface_fade")

        Box(modifier = Modifier.fillMaxSize().background(animBg)) {
            Scaffold(
                containerColor = animBg,
                snackbarHost = { SnackbarHost(snackbarHostState) },
                bottomBar = {
                    NavigationBar(
                        containerColor = animSurface,
                        tonalElevation = 0.dp
                    ) {
                        val dlScale by animateFloatAsState(
                            if (selectedTab == 0) 1.15f else 1f,
                            spring(dampingRatio = Spring.DampingRatioMediumBouncy),
                            label = "nav0"
                        )
                        val qScale by animateFloatAsState(
                            if (selectedTab == 1) 1.15f else 1f,
                            spring(dampingRatio = Spring.DampingRatioMediumBouncy),
                            label = "nav1"
                        )
                        val setScale by animateFloatAsState(
                            if (selectedTab == 2) 1.15f else 1f,
                            spring(dampingRatio = Spring.DampingRatioMediumBouncy),
                            label = "nav2"
                        )
                        NavigationBarItem(
                            selected = selectedTab == 0,
                            onClick = { selectedTab = 0 },
                            icon = {
                                Icon(
                                    Icons.Outlined.Download,
                                    contentDescription = t.tabDownload,
                                    modifier = Modifier.scale(dlScale)
                                )
                            },
                            label = { Text(t.tabDownload, fontSize = 11.sp, fontWeight = FontWeight.Medium) }
                        )
                        NavigationBarItem(
                            selected = selectedTab == 1,
                            onClick = { selectedTab = 1 },
                            icon = {
                                Icon(
                                    Icons.AutoMirrored.Outlined.List,
                                    contentDescription = t.tabQueue,
                                    modifier = Modifier.scale(qScale)
                                )
                            },
                            label = {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text("${t.tabQueue} (", fontSize = 11.sp, fontWeight = FontWeight.Medium)
                                    AnimatedContent(
                                        targetState = jobs.size,
                                        transitionSpec = {
                                            (slideInVertically { -it } + fadeIn()) togetherWith
                                                (slideOutVertically { it } + fadeOut())
                                        },
                                        label = "queue_count"
                                    ) { count ->
                                        Text("$count", fontSize = 11.sp, fontWeight = FontWeight.Bold)
                                    }
                                    Text(")", fontSize = 11.sp, fontWeight = FontWeight.Medium)
                                }
                            }
                        )
                        NavigationBarItem(
                            selected = selectedTab == 2,
                            onClick = { selectedTab = 2 },
                            icon = {
                                Icon(
                                    Icons.Outlined.Settings,
                                    contentDescription = t.tabSettings,
                                    modifier = Modifier.scale(setScale)
                                )
                            },
                            label = { Text(t.tabSettings, fontSize = 11.sp, fontWeight = FontWeight.Medium) }
                        )
                    }
                }
            ) { innerPadding ->
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(innerPadding)
                        .padding(horizontal = 16.dp, vertical = 12.dp)
                ) {
                    // Header superior Material Expressive con logo interactivo y badge de actualización
                    val logoBounce = remember { Animatable(0f) }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier.clickable(
                                interactionSource = remember { MutableInteractionSource() },
                                indication = null
                            ) {
                                uiScope.launch {
                                    logoBounce.animateTo(5f, tween(90))
                                    logoBounce.animateTo(
                                        0f,
                                        spring(dampingRatio = Spring.DampingRatioMediumBouncy)
                                    )
                                }
                            }
                        ) {
                            MonoDropLogoCanvas(size = 38.dp, arrowOffsetY = logoBounce.value)
                            Spacer(Modifier.width(10.dp))
                            Column {
                                Text(
                                    text = "MONODROP",
                                    fontSize = 18.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                    letterSpacing = 0.8.sp,
                                    color = cs.onBackground
                                )
                                Text(
                                    text = "YOUTUBE · TIKTOK · INSTAGRAM · X · +1800",
                                    fontSize = 9.5.sp,
                                    color = cs.onSurfaceVariant
                                )
                            }
                        }

                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            AnimatedVisibility(
                                visible = updateState.updateAvailable,
                                enter = scaleIn(spring(dampingRatio = Spring.DampingRatioMediumBouncy)) + fadeIn(),
                                exit = scaleOut() + fadeOut()
                            ) {
                                Surface(
                                    shape = RoundedCornerShape(10.dp),
                                    color = cs.secondary,
                                    modifier = Modifier.clickable { selectedTab = 2 }
                                ) {
                                    Row(
                                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 6.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        Icon(
                                            Icons.Outlined.SystemUpdate,
                                            contentDescription = null,
                                            tint = Color(0xFF052E16),
                                            modifier = Modifier.size(13.dp)
                                        )
                                        Spacer(Modifier.width(4.dp))
                                        Text(
                                            text = "v${updateState.latestVersion}",
                                            fontSize = 10.sp,
                                            fontWeight = FontWeight.ExtraBold,
                                            color = Color(0xFF052E16)
                                        )
                                    }
                                }
                            }
                            EngineStatusBadge(
                                ready = engineReady,
                                label = if (engineReady) t.enginesReady else t.enginesLoading
                            )
                        }
                    }

                    Spacer(Modifier.height(14.dp))

                    // Transiciones expresivas entre pestañas
                    AnimatedContent(
                        targetState = selectedTab,
                        transitionSpec = {
                            val dir = if (targetState > initialState) 1 else -1
                            (slideInHorizontally(
                                animationSpec = spring(
                                    dampingRatio = Spring.DampingRatioNoBouncy,
                                    stiffness = Spring.StiffnessMediumLow
                                )
                            ) { it / 5 * dir } + fadeIn(tween(220))) togetherWith
                                (slideOutHorizontally(tween(180)) { -it / 6 * dir } + fadeOut(tween(150)))
                        },
                        label = "tab_transition"
                    ) { tab ->
                        when (tab) {
                            0 -> DownloadTab(
                                t = t,
                                urlInput = urlInput,
                                onUrlChange = { urlInput = it },
                                batchMode = batchMode,
                                onToggleBatch = { batchMode = !batchMode },
                                onPaste = {
                                    val text = clipboard.getText()?.text.orEmpty()
                                    val urls = UrlUtils.extractUrls(text)
                                    if (urls.size > 1) {
                                        batchMode = true
                                        urlInput = urls.joinToString("\n")
                                    } else if (urls.size == 1) {
                                        urlInput = urls.first()
                                    } else {
                                        urlInput = text.trim()
                                    }
                                },
                                showPresets = settings.showPresets,
                                presets = settings.presets,
                                isAudio = isAudio,
                                onModeChange = { isAudio = it },
                                videoNoAudio = videoNoAudio,
                                onVideoNoAudioChange = { videoNoAudio = it },
                                videoQuality = videoQuality,
                                onVideoQualityChange = { videoQuality = it },
                                videoFormat = videoFormat,
                                onVideoFormatChange = { videoFormat = it },
                                audioFormat = audioFormat,
                                onAudioFormatChange = { audioFormat = it },
                                audioQuality = audioQuality,
                                onAudioQualityChange = { audioQuality = it },
                                showAdvanced = showAdvanced,
                                onToggleAdvanced = { showAdvanced = !showAdvanced },
                                cookiesFilePath = settings.cookiesFilePath,
                                onPickCookiesFile = onPickCookiesFile,
                                onClearCookiesFile = {
                                    engine.updateSettings { it.copy(cookiesFilePath = "") }
                                },
                                outputFolderLabel = settings.customOutputLabel.ifBlank { "Downloads/" },
                                hasCustomFolder = settings.customOutputTreeUri.isNotBlank(),
                                onPickOutputFolder = onPickOutputFolder,
                                onResetOutputFolder = {
                                    engine.updateSettings {
                                        it.copy(customOutputTreeUri = "", customOutputLabel = "")
                                    }
                                },
                                allowPlaylist = allowPlaylist,
                                onAllowPlaylistChange = { allowPlaylist = it },
                                embedSubs = embedSubs,
                                onEmbedSubsChange = { embedSubs = it },
                                justAdded = justAdded,
                                onDownload = {
                                    val urls = UrlUtils.extractUrls(urlInput)
                                    val count = engine.enqueue(
                                        urls = urls,
                                        isAudio = isAudio,
                                        videoNoAudio = videoNoAudio,
                                        quality = videoQuality,
                                        format = if (isAudio) audioFormat else videoFormat,
                                        audioQuality = audioQuality,
                                        allowPlaylist = allowPlaylist,
                                        embedSubs = embedSubs
                                    )
                                    if (count > 0) {
                                        urlInput = ""
                                        justAdded = true
                                        uiScope.launch {
                                            snackbarHostState.showSnackbar("${t.addedToQueue} ($count)")
                                        }
                                    }
                                }
                            )

                            1 -> QueueTab(
                                t = t,
                                jobs = jobs,
                                filter = jobFilter,
                                onFilterChange = { jobFilter = it },
                                search = jobSearch,
                                onSearchChange = { jobSearch = it },
                                onClear = { engine.clearFinished() },
                                onOpen = onOpenMediaUri,
                                onRetry = { engine.retryJob(it) },
                                onCancel = { engine.cancelJob(it) },
                                onRemove = { engine.removeJob(it) }
                            )

                            else -> SettingsTab(
                                t = t,
                                engine = engine,
                                updatingEngine = updatingEngine,
                                updateState = updateState,
                                onPickOutputFolder = onPickOutputFolder,
                                onOpenUrl = onOpenUrl,
                                onToast = { msg -> uiScope.launch { snackbarHostState.showSnackbar(msg) } }
                            )
                        }
                    }
                }
            }

            // Splash animado de 1 segundo con Material Expressive
            AnimatedVisibility(
                visible = showSplash,
                enter = fadeIn(tween(150)),
                exit = fadeOut(tween(340)) + scaleOut(
                    targetScale = 1.06f,
                    animationSpec = tween(340, easing = FastOutSlowInEasing)
                )
            ) {
                SplashOverlay(darkTheme = settings.darkMode)
            }
        }
    }
}

@Composable
private fun SplashOverlay(darkTheme: Boolean) {
    val bg = if (darkTheme) Color(0xFF0C0C0E) else Color(0xFFF5F5F3)
    val fg = if (darkTheme) Color(0xFFF6F6F4) else Color(0xFF121214)
    val muted = if (darkTheme) Color(0xFF98989E) else Color(0xFF626266)

    val logoScale = remember { Animatable(0.65f) }
    val arrowDrop = remember { Animatable(-8f) }
    val textAlpha = remember { Animatable(0f) }
    val textSlide = remember { Animatable(18f) }

    LaunchedEffect(Unit) {
        launch {
            logoScale.animateTo(
                targetValue = 1f,
                animationSpec = spring(
                    dampingRatio = Spring.DampingRatioMediumBouncy,
                    stiffness = Spring.StiffnessLow
                )
            )
        }
        launch {
            arrowDrop.animateTo(
                targetValue = 0f,
                animationSpec = spring(
                    dampingRatio = Spring.DampingRatioMediumBouncy,
                    stiffness = Spring.StiffnessMediumLow
                )
            )
        }
        delay(140L)
        launch {
            textAlpha.animateTo(1f, tween(360, easing = FastOutSlowInEasing))
        }
        launch {
            textSlide.animateTo(
                0f,
                spring(
                    dampingRatio = Spring.DampingRatioLowBouncy,
                    stiffness = Spring.StiffnessMediumLow
                )
            )
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(bg),
        contentAlignment = Alignment.Center
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            MonoDropLogoCanvas(
                size = 86.dp,
                arrowOffsetY = arrowDrop.value,
                modifier = Modifier.scale(logoScale.value)
            )
            Spacer(Modifier.height(20.dp))
            Text(
                text = "MONODROP",
                fontSize = 26.sp,
                fontWeight = FontWeight.Black,
                letterSpacing = 3.sp,
                color = fg,
                modifier = Modifier
                    .alpha(textAlpha.value)
                    .offset(y = textSlide.value.dp)
            )
            Spacer(Modifier.height(6.dp))
            Text(
                text = "PURE MEDIA DOWNLOADER",
                fontSize = 11.sp,
                fontWeight = FontWeight.Medium,
                letterSpacing = 2.sp,
                color = muted,
                modifier = Modifier
                    .alpha(textAlpha.value * 0.85f)
                    .offset(y = textSlide.value.dp)
            )
        }
    }
}

@Composable
private fun MonoDropLogoCanvas(
    size: Dp,
    arrowOffsetY: Float = 0f,
    modifier: Modifier = Modifier
) {
    Canvas(modifier = modifier.size(size)) {
        val w = this.size.width
        val h = this.size.height
        val corner = w * 0.28f
        // Squircle oscuro minimalista
        drawRoundRect(
            color = Color(0xFF141418),
            size = Size(w, h),
            cornerRadius = CornerRadius(corner, corner)
        )
        drawRoundRect(
            color = Color(0xFFF6F6F4).copy(alpha = 0.22f),
            topLeft = Offset(w * 0.03f, h * 0.03f),
            size = Size(w * 0.94f, h * 0.94f),
            cornerRadius = CornerRadius(corner * 0.92f, corner * 0.92f),
            style = Stroke(width = w * 0.032f)
        )

        val fg = Color(0xFFF6F6F4)
        val strokeW = w * 0.088f
        val cx = w * 0.5f
        val dy = arrowOffsetY * (h / 86f)

        // Flecha de descarga centrada
        drawLine(
            color = fg,
            start = Offset(cx, h * 0.24f + dy),
            end = Offset(cx, h * 0.56f + dy),
            strokeWidth = strokeW,
            cap = StrokeCap.Round
        )
        val chevron = Path().apply {
            moveTo(w * 0.34f, h * 0.43f + dy)
            lineTo(cx, h * 0.58f + dy)
            lineTo(w * 0.66f, h * 0.43f + dy)
        }
        drawPath(
            path = chevron,
            color = fg,
            style = Stroke(width = strokeW, cap = StrokeCap.Round, join = StrokeJoin.Round)
        )

        // Bandeja curva minimalista
        val tray = Path().apply {
            moveTo(w * 0.25f, h * 0.64f)
            lineTo(w * 0.25f, h * 0.70f)
            quadraticTo(w * 0.25f, h * 0.77f, w * 0.33f, h * 0.77f)
            lineTo(w * 0.67f, h * 0.77f)
            quadraticTo(w * 0.75f, h * 0.77f, w * 0.75f, h * 0.70f)
            lineTo(w * 0.75f, h * 0.64f)
        }
        drawPath(
            path = tray,
            color = fg,
            style = Stroke(width = strokeW * 0.92f, cap = StrokeCap.Round, join = StrokeJoin.Round)
        )
    }
}

@Composable
private fun EngineStatusBadge(ready: Boolean, label: String) {
    val cs = MaterialTheme.colorScheme
    val pulse = rememberInfiniteTransition(label = "status_pulse")
    val dotAlpha by pulse.animateFloat(
        initialValue = if (ready) 1f else 0.35f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(tween(750), RepeatMode.Reverse),
        label = "dot_alpha"
    )
    Surface(
        shape = RoundedCornerShape(10.dp),
        color = cs.surface,
        border = BorderStroke(1.dp, cs.outline)
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Box(
                modifier = Modifier
                    .size(7.dp)
                    .alpha(dotAlpha)
                    .clip(CircleShape)
                    .background(if (ready) cs.secondary else cs.onSurfaceVariant)
            )
            Spacer(Modifier.width(6.dp))
            Text(
                text = label,
                fontSize = 10.sp,
                fontWeight = FontWeight.SemiBold,
                color = cs.onSurface
            )
        }
    }
}

@Composable
private fun DownloadTab(
    t: UiStrings,
    urlInput: String,
    onUrlChange: (String) -> Unit,
    batchMode: Boolean,
    onToggleBatch: () -> Unit,
    onPaste: () -> Unit,
    showPresets: Boolean,
    presets: List<Preset>,
    isAudio: Boolean,
    onModeChange: (Boolean) -> Unit,
    videoNoAudio: Boolean,
    onVideoNoAudioChange: (Boolean) -> Unit,
    videoQuality: String,
    onVideoQualityChange: (String) -> Unit,
    videoFormat: String,
    onVideoFormatChange: (String) -> Unit,
    audioFormat: String,
    onAudioFormatChange: (String) -> Unit,
    audioQuality: String,
    onAudioQualityChange: (String) -> Unit,
    showAdvanced: Boolean,
    onToggleAdvanced: () -> Unit,
    cookiesFilePath: String,
    onPickCookiesFile: () -> Unit,
    onClearCookiesFile: () -> Unit,
    outputFolderLabel: String,
    hasCustomFolder: Boolean,
    onPickOutputFolder: () -> Unit,
    onResetOutputFolder: () -> Unit,
    allowPlaylist: Boolean,
    onAllowPlaylistChange: (Boolean) -> Unit,
    embedSubs: Boolean,
    onEmbedSubsChange: (Boolean) -> Unit,
    justAdded: Boolean,
    onDownload: () -> Unit
) {
    val cs = MaterialTheme.colorScheme
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Surface(
            shape = RoundedCornerShape(18.dp),
            color = cs.surface,
            border = BorderStroke(1.dp, cs.outline)
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                OutlinedTextField(
                    value = urlInput,
                    onValueChange = onUrlChange,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = !batchMode,
                    minLines = if (batchMode) 3 else 1,
                    maxLines = if (batchMode) 5 else 1,
                    shape = RoundedCornerShape(12.dp),
                    placeholder = {
                        Text(
                            if (batchMode) t.batchHint else t.urlHint,
                            fontSize = 13.sp,
                            color = cs.onSurfaceVariant
                        )
                    }
                )

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(
                        onClick = onPaste,
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier.weight(1f)
                    ) {
                        Text(t.paste, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    }
                    val batchBg by animateColorAsState(
                        if (batchMode) cs.primary else cs.surfaceVariant,
                        tween(220),
                        label = "batch_bg"
                    )
                    val batchFg by animateColorAsState(
                        if (batchMode) cs.onPrimary else cs.onSurface,
                        tween(220),
                        label = "batch_fg"
                    )
                    Surface(
                        shape = RoundedCornerShape(10.dp),
                        color = batchBg,
                        border = BorderStroke(1.dp, if (batchMode) cs.primary else cs.outline),
                        modifier = Modifier
                            .weight(1f)
                            .height(40.dp)
                            .clickable { onToggleBatch() }
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Text(t.batch, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = batchFg)
                        }
                    }
                }

                AnimatedVisibility(
                    visible = showPresets && presets.isNotEmpty(),
                    enter = expandVertically(spring(stiffness = Spring.StiffnessMediumLow)) + fadeIn(),
                    exit = shrinkVertically() + fadeOut()
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        presets.forEach { preset ->
                            val active = isAudio == preset.isAudio &&
                                if (preset.isAudio) {
                                    audioFormat == preset.format && audioQuality == preset.audioQuality
                                } else {
                                    videoQuality == preset.quality && videoFormat == preset.format
                                }
                            val chipBg by animateColorAsState(
                                if (active) cs.primary else cs.surfaceVariant,
                                tween(200),
                                label = "chip_bg"
                            )
                            val chipFg by animateColorAsState(
                                if (active) cs.onPrimary else cs.onSurface,
                                tween(200),
                                label = "chip_fg"
                            )
                            val chipRadius by animateDpAsState(
                                if (active) 14.dp else 8.dp,
                                spring(dampingRatio = Spring.DampingRatioMediumBouncy),
                                label = "chip_radius"
                            )
                            Surface(
                                shape = RoundedCornerShape(chipRadius),
                                color = chipBg,
                                border = BorderStroke(1.dp, if (active) cs.primary else cs.outline),
                                modifier = Modifier.clickable {
                                    if (active) {
                                        onModeChange(false)
                                        onVideoQualityChange("best")
                                        onVideoFormatChange("mp4")
                                    } else {
                                        onModeChange(preset.isAudio)
                                        if (preset.isAudio) {
                                            onAudioFormatChange(preset.format)
                                            onAudioQualityChange(preset.audioQuality)
                                        } else {
                                            onVideoQualityChange(preset.quality)
                                            onVideoFormatChange(preset.format)
                                        }
                                    }
                                }
                            ) {
                                Text(
                                    text = preset.name,
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    color = chipFg,
                                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp)
                                )
                            }
                        }
                    }
                }

                // Selector Material Expressive VIDEO / SOLO AUDIO con morphing de forma
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    ExpressiveModeButton(
                        label = t.modeVideo,
                        selected = !isAudio,
                        onClick = { onModeChange(false) },
                        modifier = Modifier.weight(1f)
                    )
                    ExpressiveModeButton(
                        label = t.modeAudio,
                        selected = isAudio,
                        onClick = { onModeChange(true) },
                        modifier = Modifier.weight(1f)
                    )
                }

                // Selectores Calidad + Formato con transición suave al cambiar de modo
                AnimatedContent(
                    targetState = isAudio,
                    transitionSpec = {
                        (fadeIn(tween(200)) + scaleIn(initialScale = 0.97f, animationSpec = tween(200))) togetherWith
                            fadeOut(tween(140))
                    },
                    label = "mode_options"
                ) { audio ->
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (!audio) {
                            MonoDropdown(
                                label = t.quality,
                                selectedValue = videoQuality,
                                options = listOf(
                                    "best" to t.bestAvailable,
                                    "2160" to "2160p (4K)",
                                    "1440" to "1440p (2K)",
                                    "1080" to "1080p (Full HD)",
                                    "720" to "720p (HD)",
                                    "480" to "480p (SD)"
                                ),
                                onSelect = onVideoQualityChange,
                                modifier = Modifier.weight(1f)
                            )
                            MonoDropdown(
                                label = t.format,
                                selectedValue = videoFormat,
                                options = listOf("mp4" to "MP4", "mkv" to "MKV", "webm" to "WEBM", "gif" to "GIF"),
                                onSelect = onVideoFormatChange,
                                modifier = Modifier.weight(1f)
                            )
                        } else {
                            MonoDropdown(
                                label = t.audioFormat,
                                selectedValue = audioFormat,
                                options = listOf(
                                    "mp3" to "MP3",
                                    "m4a" to "M4A / AAC",
                                    "flac" to "FLAC",
                                    "wav" to "WAV",
                                    "opus" to "OPUS",
                                    "ogg" to "OGG"
                                ),
                                onSelect = onAudioFormatChange,
                                modifier = Modifier.weight(1f)
                            )
                            MonoDropdown(
                                label = t.audioBitrate,
                                selectedValue = audioQuality,
                                options = listOf(
                                    "0" to t.bestAvailable,
                                    "320K" to "320 kbps",
                                    "256K" to "256 kbps",
                                    "192K" to "192 kbps",
                                    "128K" to "128 kbps"
                                ),
                                onSelect = onAudioQualityChange,
                                modifier = Modifier.weight(1f)
                            )
                        }
                    }
                }

                AnimatedVisibility(
                    visible = !isAudio,
                    enter = expandVertically(spring(stiffness = Spring.StiffnessMediumLow)) + fadeIn(),
                    exit = shrinkVertically() + fadeOut()
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(8.dp))
                            .clickable { onVideoNoAudioChange(!videoNoAudio) }
                    ) {
                        Checkbox(checked = videoNoAudio, onCheckedChange = onVideoNoAudioChange)
                        Text(t.muteVideo, fontSize = 13.sp, color = cs.onSurface)
                    }
                }

                // Selector de carpeta de destino (por defecto Downloads/)
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = cs.surfaceVariant,
                    border = BorderStroke(1.dp, cs.outline)
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Column(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(3.dp)
                        ) {
                            Text(
                                text = t.outputFolder,
                                fontSize = 9.5.sp,
                                fontWeight = FontWeight.SemiBold,
                                color = cs.onSurfaceVariant
                            )
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                Icon(
                                    Icons.Outlined.Folder,
                                    contentDescription = null,
                                    tint = cs.onSurfaceVariant,
                                    modifier = Modifier.size(16.dp)
                                )
                                Text(
                                    text = outputFolderLabel,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.Medium,
                                    color = cs.onSurface,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                        }
                        if (hasCustomFolder) {
                            IconButton(
                                onClick = onResetOutputFolder,
                                modifier = Modifier.size(28.dp)
                            ) {
                                Icon(
                                    Icons.Outlined.Close,
                                    contentDescription = t.resetFolder,
                                    modifier = Modifier.size(16.dp)
                                )
                            }
                        }
                        OutlinedButton(
                            onClick = onPickOutputFolder,
                            shape = RoundedCornerShape(8.dp)
                        ) {
                            Text(t.changeFolder, fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold)
                        }
                    }
                }

                // Opciones Avanzadas con animación spring y chevron giratorio
                val chevRot by animateFloatAsState(
                    if (showAdvanced) 180f else 0f,
                    spring(dampingRatio = Spring.DampingRatioMediumBouncy),
                    label = "adv_chevron"
                )
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = cs.surfaceVariant,
                    border = BorderStroke(1.dp, cs.outline)
                ) {
                    Column(modifier = Modifier.padding(12.dp)) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onToggleAdvanced() },
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                t.advanced,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.SemiBold,
                                color = cs.onSurfaceVariant
                            )
                            Icon(
                                imageVector = Icons.Outlined.KeyboardArrowDown,
                                contentDescription = null,
                                tint = cs.onSurfaceVariant,
                                modifier = Modifier
                                    .size(18.dp)
                                    .rotate(chevRot)
                            )
                        }
                        AnimatedVisibility(
                            visible = showAdvanced,
                            enter = expandVertically(
                                spring(
                                    dampingRatio = Spring.DampingRatioLowBouncy,
                                    stiffness = Spring.StiffnessMediumLow
                                )
                            ) + fadeIn(tween(200)),
                            exit = shrinkVertically(tween(180)) + fadeOut(tween(120))
                        ) {
                            Column(modifier = Modifier.padding(top = 10.dp)) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                                ) {
                                    OutlinedButton(
                                        onClick = onPickCookiesFile,
                                        shape = RoundedCornerShape(8.dp)
                                    ) {
                                        Text(t.cookiesBtn, fontSize = 11.sp)
                                    }
                                    if (cookiesFilePath.isNotBlank()) {
                                        Text(
                                            text = File(cookiesFilePath).name,
                                            fontSize = 12.sp,
                                            color = cs.secondary,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f)
                                        )
                                        IconButton(onClick = onClearCookiesFile, modifier = Modifier.size(28.dp)) {
                                            Icon(Icons.Outlined.Close, contentDescription = null, modifier = Modifier.size(16.dp))
                                        }
                                    }
                                }
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Checkbox(checked = allowPlaylist, onCheckedChange = onAllowPlaylistChange)
                                    Text(t.playlistFull, fontSize = 13.sp, color = cs.onSurface)
                                    if (!isAudio) {
                                        Spacer(Modifier.width(12.dp))
                                        Checkbox(checked = embedSubs, onCheckedChange = onEmbedSubsChange)
                                        Text(t.subtitles, fontSize = 13.sp, color = cs.onSurface)
                                    }
                                }
                            }
                        }
                    }
                }

                // Botón CTA expresivo con rebote táctil y confirmación animada
                val ctaInteraction = remember { MutableInteractionSource() }
                val ctaPressed by ctaInteraction.collectIsPressedAsState()
                val ctaScale by animateFloatAsState(
                    if (ctaPressed) 0.96f else 1f,
                    spring(dampingRatio = Spring.DampingRatioMediumBouncy, stiffness = Spring.StiffnessMedium),
                    label = "cta_scale"
                )
                val ctaRadius by animateDpAsState(
                    if (ctaPressed || justAdded) 24.dp else 14.dp,
                    spring(dampingRatio = Spring.DampingRatioMediumBouncy),
                    label = "cta_radius"
                )
                val ctaBg by animateColorAsState(
                    if (justAdded) cs.secondary else cs.primary,
                    tween(260),
                    label = "cta_bg"
                )
                val ctaFg by animateColorAsState(
                    if (justAdded) Color(0xFF052E16) else cs.onPrimary,
                    tween(260),
                    label = "cta_fg"
                )

                Button(
                    onClick = onDownload,
                    interactionSource = ctaInteraction,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(52.dp)
                        .scale(ctaScale),
                    shape = RoundedCornerShape(ctaRadius),
                    colors = ButtonDefaults.buttonColors(containerColor = ctaBg, contentColor = ctaFg)
                ) {
                    if (justAdded) {
                        Icon(Icons.Outlined.Check, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(t.addedToQueue.uppercase(), fontWeight = FontWeight.Bold, fontSize = 13.sp)
                    } else {
                        Text("↓  ${t.downloadNow}", fontWeight = FontWeight.ExtraBold, fontSize = 13.5.sp, letterSpacing = 0.6.sp)
                    }
                }
            }
        }
    }
}

@Composable
private fun QueueTab(
    t: UiStrings,
    jobs: List<DownloadJob>,
    filter: JobFilter,
    onFilterChange: (JobFilter) -> Unit,
    search: String,
    onSearchChange: (String) -> Unit,
    onClear: () -> Unit,
    onOpen: (String) -> Unit,
    onRetry: (String) -> Unit,
    onCancel: (String) -> Unit,
    onRemove: (String) -> Unit
) {
    val cs = MaterialTheme.colorScheme
    Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf(
                    JobFilter.ALL to t.filterAll,
                    JobFilter.ACTIVE to t.filterActive,
                    JobFilter.DONE to t.filterDone
                ).forEach { (f, lbl) ->
                    val sel = filter == f
                    val bg by animateColorAsState(if (sel) cs.primary else cs.surface, tween(180), label = "f_bg")
                    val fg by animateColorAsState(if (sel) cs.onPrimary else cs.onSurface, tween(180), label = "f_fg")
                    val rad by animateDpAsState(if (sel) 12.dp else 7.dp, spring(dampingRatio = Spring.DampingRatioMediumBouncy), label = "f_rad")
                    Surface(
                        shape = RoundedCornerShape(rad),
                        color = bg,
                        border = BorderStroke(1.dp, if (sel) cs.primary else cs.outline),
                        modifier = Modifier.clickable { onFilterChange(f) }
                    ) {
                        Text(
                            text = lbl,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = fg,
                            modifier = Modifier.padding(horizontal = 11.dp, vertical = 7.dp)
                        )
                    }
                }
            }
            OutlinedButton(onClick = onClear, shape = RoundedCornerShape(8.dp)) {
                Text(t.clear, fontSize = 11.sp)
            }
        }

        AnimatedVisibility(visible = jobs.size >= 4 || search.isNotBlank()) {
            OutlinedTextField(
                value = search,
                onValueChange = onSearchChange,
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
                shape = RoundedCornerShape(10.dp),
                placeholder = { Text(t.searchHint, fontSize = 13.sp, color = cs.onSurfaceVariant) }
            )
        }

        val q = search.trim().lowercase()
        val filtered = jobs.filter { job ->
            val stOk = when (filter) {
                JobFilter.ALL -> true
                JobFilter.ACTIVE -> job.status in setOf(JobStatus.QUEUED, JobStatus.DOWNLOADING, JobStatus.PROCESSING)
                JobFilter.DONE -> job.status == JobStatus.COMPLETED
            }
            stOk && (q.isEmpty() || job.title.lowercase().contains(q) || job.format.lowercase().contains(q))
        }

        if (filtered.isEmpty()) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text(t.emptyQueue, color = cs.onSurfaceVariant, fontSize = 14.sp)
            }
        } else {
            LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                items(filtered, key = { it.id }) { job ->
                    Box(modifier = Modifier.animateItem()) {
                        JobCard(
                            t = t,
                            job = job,
                            onOpen = onOpen,
                            onRetry = onRetry,
                            onCancel = onCancel,
                            onRemove = onRemove
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun JobCard(
    t: UiStrings,
    job: DownloadJob,
    onOpen: (String) -> Unit,
    onRetry: (String) -> Unit,
    onCancel: (String) -> Unit,
    onRemove: (String) -> Unit
) {
    val cs = MaterialTheme.colorScheme
    val active = job.status in setOf(JobStatus.QUEUED, JobStatus.DOWNLOADING, JobStatus.PROCESSING)
    val smoothProgress by animateFloatAsState(
        targetValue = if (job.status == JobStatus.COMPLETED) 1f else job.progress,
        animationSpec = spring(stiffness = Spring.StiffnessLow),
        label = "job_progress"
    )
    val borderPulse = rememberInfiniteTransition(label = "card_pulse")
    val activeBorderAlpha by borderPulse.animateFloat(
        initialValue = 0.25f,
        targetValue = 0.9f,
        animationSpec = infiniteRepeatable(tween(900), RepeatMode.Reverse),
        label = "active_border_alpha"
    )
    val cardBorder = if (active) cs.primary.copy(alpha = activeBorderAlpha) else cs.outline
    Surface(
        shape = RoundedCornerShape(14.dp),
        color = cs.surface,
        border = BorderStroke(if (active) 1.4.dp else 1.dp, cardBorder)
    ) {
        Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(7.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = job.title,
                    fontSize = 13.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = cs.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
                if (!active) {
                    IconButton(onClick = { onRemove(job.id) }, modifier = Modifier.size(26.dp)) {
                        Icon(Icons.Outlined.Close, contentDescription = null, modifier = Modifier.size(16.dp))
                    }
                }
            }

            val badge = buildString {
                if (job.isAudio) append("AUDIO · ${job.format.uppercase()}")
                else {
                    append(if (job.quality == "best") "MAX" else "${job.quality}P")
                    append(" · ${job.format.uppercase()}")
                    if (job.videoNoAudio) append(" · MUTE")
                }
            }
            Surface(shape = RoundedCornerShape(6.dp), color = cs.primary) {
                Text(
                    text = badge,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.Bold,
                    color = cs.onPrimary,
                    modifier = Modifier.padding(horizontal = 7.dp, vertical = 2.dp)
                )
            }

            LinearProgressIndicator(
                progress = { smoothProgress },
                modifier = Modifier
                    .fillMaxWidth()
                    .height(7.dp)
                    .clip(RoundedCornerShape(4.dp)),
                color = when (job.status) {
                    JobStatus.COMPLETED -> cs.secondary
                    JobStatus.ERROR, JobStatus.CANCELLED -> cs.error
                    else -> cs.primary
                },
                trackColor = cs.surfaceVariant
            )

            if (job.error.isNotBlank()) {
                Text(job.error, fontSize = 11.sp, color = cs.error, maxLines = 2)
            }

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (active) {
                    OutlinedButton(onClick = { onCancel(job.id) }, shape = RoundedCornerShape(8.dp)) {
                        Text(t.cancel, fontSize = 11.sp)
                    }
                }
                if (job.status == JobStatus.ERROR || job.status == JobStatus.CANCELLED) {
                    Button(onClick = { onRetry(job.id) }, shape = RoundedCornerShape(8.dp)) {
                        Icon(Icons.Outlined.Refresh, contentDescription = null, modifier = Modifier.size(15.dp))
                        Spacer(Modifier.width(4.dp))
                        Text(t.retry, fontSize = 11.sp)
                    }
                }
                if (job.status == JobStatus.COMPLETED && job.outputUri.isNotBlank()) {
                    Button(onClick = { onOpen(job.outputUri) }, shape = RoundedCornerShape(8.dp)) {
                        Icon(Icons.Outlined.PlayArrow, contentDescription = null, modifier = Modifier.size(15.dp))
                        Spacer(Modifier.width(4.dp))
                        Text(t.openFile, fontSize = 11.sp)
                    }
                }
            }
        }
    }
}

@Composable
private fun SettingsTab(
    t: UiStrings,
    engine: DownloadEngine,
    updatingEngine: Boolean,
    updateState: UpdateState,
    onPickOutputFolder: () -> Unit,
    onOpenUrl: (String) -> Unit,
    onToast: (String) -> Unit
) {
    val settings by engine.settings.collectAsState()
    val cs = MaterialTheme.colorScheme

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Surface(
            shape = RoundedCornerShape(18.dp),
            color = cs.surface,
            border = BorderStroke(1.dp, cs.outline)
        ) {
            Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    "${t.settingsTitle} · v${BuildConfig.VERSION_NAME}",
                    fontWeight = FontWeight.Bold,
                    fontSize = 14.sp,
                    color = cs.onSurface
                )

                MonoDropdown(
                    label = t.language,
                    selectedValue = settings.langCode,
                    options = SUPPORTED_LANGS.map { it.code to it.nativeName },
                    onSelect = { code -> engine.updateSettings { it.copy(langCode = code) } },
                    modifier = Modifier.fillMaxWidth()
                )

                // Carpeta de descargas configurable también desde Ajustes
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(t.outputFolder, fontSize = 10.sp, fontWeight = FontWeight.SemiBold, color = cs.onSurfaceVariant)
                        Text(
                            text = settings.customOutputLabel.ifBlank { "Downloads/" },
                            fontSize = 13.sp,
                            color = cs.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        if (settings.customOutputTreeUri.isNotBlank()) {
                            OutlinedButton(
                                onClick = {
                                    engine.updateSettings {
                                        it.copy(customOutputTreeUri = "", customOutputLabel = "")
                                    }
                                },
                                shape = RoundedCornerShape(8.dp)
                            ) {
                                Text(t.resetFolder, fontSize = 10.sp)
                            }
                        }
                        OutlinedButton(onClick = onPickOutputFolder, shape = RoundedCornerShape(8.dp)) {
                            Text(t.changeFolder, fontSize = 10.5.sp)
                        }
                    }
                }

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MonoDropdown(
                        label = t.speedLimit,
                        selectedValue = settings.rateLimit,
                        options = listOf(
                            "unlimited" to t.unlimited,
                            "500K" to "500 KB/s",
                            "1M" to "1 MB/s",
                            "5M" to "5 MB/s",
                            "10M" to "10 MB/s"
                        ),
                        onSelect = { v -> engine.updateSettings { it.copy(rateLimit = v) } },
                        modifier = Modifier.weight(1f)
                    )
                    MonoDropdown(
                        label = t.maxConcurrent,
                        selectedValue = settings.maxConcurrent.toString(),
                        options = listOf("1" to "1", "2" to "2", "3" to "3"),
                        onSelect = { v ->
                            engine.updateSettings { it.copy(maxConcurrent = v.toIntOrNull() ?: 2) }
                        },
                        modifier = Modifier.weight(1f)
                    )
                }

                SettingSwitch(t.darkMode, settings.darkMode) { v ->
                    engine.updateSettings { it.copy(darkMode = v) }
                }
                SettingSwitch(t.embedMetadata, settings.embedMetadata) { v ->
                    engine.updateSettings { it.copy(embedMetadata = v) }
                }
                SettingSwitch(t.notifyDone, settings.notifyOnComplete) { v ->
                    engine.updateSettings { it.copy(notifyOnComplete = v) }
                }
                SettingSwitch(t.showPresets, settings.showPresets) { v ->
                    engine.updateSettings { it.copy(showPresets = v) }
                }

                OutlinedButton(
                    onClick = { engine.updateYtDlp(onToast) },
                    enabled = !updatingEngine,
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text(
                        if (updatingEngine) "..." else t.updateEngine,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
        }

        // Tarjeta de Actualizaciones de la App (GitHub Releases con resumen limpio)
        Surface(
            shape = RoundedCornerShape(18.dp),
            color = cs.surface,
            border = BorderStroke(1.dp, if (updateState.updateAvailable) cs.secondary else cs.outline)
        ) {
            Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(t.updatesTitle, fontWeight = FontWeight.Bold, fontSize = 13.sp, color = cs.onSurface)
                    OutlinedButton(
                        onClick = { engine.checkAppUpdates() },
                        enabled = !updateState.checking,
                        shape = RoundedCornerShape(8.dp)
                    ) {
                        Text(
                            if (updateState.checking) t.checkingUpdates else t.checkUpdates,
                            fontSize = 10.5.sp,
                            fontWeight = FontWeight.SemiBold
                        )
                    }
                }

                val statusMsg = when {
                    updateState.error != null -> updateState.error
                    updateState.updateAvailable -> "${t.updateAvailable} v${updateState.latestVersion}"
                    updateState.checked -> t.upToDate
                    else -> "v${BuildConfig.VERSION_NAME}"
                }
                Text(
                    text = statusMsg,
                    fontSize = 12.5.sp,
                    color = if (updateState.updateAvailable) cs.secondary else cs.onSurfaceVariant
                )

                AnimatedVisibility(visible = updateState.updateAvailable && updateState.summary.isNotEmpty()) {
                    Surface(
                        shape = RoundedCornerShape(10.dp),
                        color = cs.surfaceVariant,
                        border = BorderStroke(1.dp, cs.outline)
                    ) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(10.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            updateState.summary.forEach { item ->
                                Text("• $item", fontSize = 12.sp, color = cs.onSurface)
                            }
                        }
                    }
                }

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (updateState.updateAvailable && updateState.apkUrl.isNotBlank()) {
                        Button(
                            onClick = { onOpenUrl(updateState.apkUrl) },
                            shape = RoundedCornerShape(8.dp)
                        ) {
                            Text(t.downloadUpdate, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                    OutlinedButton(
                        onClick = {
                            onOpenUrl(
                                updateState.releaseUrl.ifBlank {
                                    "https://github.com/${DownloadEngine.GITHUB_REPO}/releases"
                                }
                            )
                        },
                        shape = RoundedCornerShape(8.dp)
                    ) {
                        Text(t.viewGithub, fontSize = 11.sp)
                    }
                }
            }
        }
    }
}

@Composable
private fun SettingSwitch(label: String, checked: Boolean, onCheckedChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Text(label, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurface)
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@Composable
private fun ExpressiveModeButton(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val cs = MaterialTheme.colorScheme
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val scale by animateFloatAsState(
        if (pressed) 0.95f else 1f,
        spring(dampingRatio = Spring.DampingRatioMediumBouncy),
        label = "mode_scale"
    )
    val radius by animateDpAsState(
        if (selected) 20.dp else 10.dp,
        spring(dampingRatio = Spring.DampingRatioMediumBouncy, stiffness = Spring.StiffnessMediumLow),
        label = "mode_radius"
    )
    val bg by animateColorAsState(if (selected) cs.primary else cs.surfaceVariant, tween(220), label = "mode_bg")
    val fg by animateColorAsState(if (selected) cs.onPrimary else cs.onSurfaceVariant, tween(220), label = "mode_fg")

    Surface(
        shape = RoundedCornerShape(radius),
        color = bg,
        border = BorderStroke(1.dp, if (selected) cs.primary else cs.outline),
        modifier = modifier
            .height(44.dp)
            .scale(scale)
            .clickable(interactionSource = interaction, indication = null) { onClick() }
    ) {
        Box(contentAlignment = Alignment.Center) {
            Text(
                text = label,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = 0.5.sp,
                color = fg
            )
        }
    }
}

@Composable
private fun MonoDropdown(
    label: String,
    selectedValue: String,
    options: List<Pair<String, String>>,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier
) {
    val cs = MaterialTheme.colorScheme
    var expanded by remember { mutableStateOf(false) }
    val currentLabel = options.firstOrNull { it.first == selectedValue }?.second ?: selectedValue
    val chevRot by animateFloatAsState(
        if (expanded) 180f else 0f,
        spring(dampingRatio = Spring.DampingRatioMediumBouncy),
        label = "dd_chev"
    )

    Column(modifier = modifier) {
        Text(
            text = label,
            fontSize = 10.sp,
            fontWeight = FontWeight.SemiBold,
            color = cs.onSurfaceVariant
        )
        Spacer(Modifier.height(4.dp))
        Box {
            Surface(
                shape = RoundedCornerShape(10.dp),
                color = cs.surfaceVariant,
                border = BorderStroke(1.dp, if (expanded) cs.primary else cs.outline),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(44.dp)
                    .clickable { expanded = true }
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(horizontal = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(
                        text = currentLabel,
                        fontSize = 13.sp,
                        color = cs.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f)
                    )
                    Icon(
                        imageVector = Icons.Outlined.KeyboardArrowDown,
                        contentDescription = null,
                        tint = cs.onSurfaceVariant,
                        modifier = Modifier
                            .size(18.dp)
                            .rotate(chevRot)
                    )
                }
            }
            DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
                options.forEach { (v, l) ->
                    DropdownMenuItem(
                        text = { Text(l, fontSize = 13.sp) },
                        onClick = {
                            onSelect(v)
                            expanded = false
                        }
                    )
                }
            }
        }
    }
}
