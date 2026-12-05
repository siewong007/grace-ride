package org.pjstatecm.graceride.ui.screens.traffic

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.net.Uri
import android.text.TextPaint
import androidx.core.content.FileProvider
import androidx.core.graphics.createBitmap
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.data.api.PlanDataDto
import org.pjstatecm.graceride.domain.EffectiveVisitor
import org.pjstatecm.graceride.domain.KlTime
import java.io.File
import java.io.FileOutputStream

/**
 * Renders the event transport board into a clean shareable PNG matching web `planImageExport.ts`
 * and exposes it through the app's FileProvider (`shared_plans/`).
 */
object PlanImageExporter {

    internal data class Group(val header: String, val rows: List<String>)
    internal data class ShareablePlan(val title: String, val date: String, val groups: List<Group>)

    private val wordBreak = Regex("[\\s\\p{Z}\uFEFF]+")
    private val letterOrNumber = Regex("[\\p{L}\\p{N}]")

    /** Matches the web boardInitials rule, including proxy bookings, leading-paren prefixes, and non-Latin names. */
    private fun initials(name: String): String {
        val cleaned = name.replace(Regex("""^\s*[(（][^)）]*[)）]\s*"""), "")
        val riderName = cleaned.substringBefore('(').substringBefore('（')
        return wordBreak.splitToSequence(riderName)
            .filter { it.isNotEmpty() }
            .take(3)
            .mapNotNull { word -> letterOrNumber.find(word)?.value?.uppercase()?.plus(".") }
            .joinToString("")
            .ifEmpty { "–" }
    }

    internal fun shareablePlan(
        plan: PlanDataDto,
        assign: Map<Long, Long?>,
        visitors: List<EffectiveVisitor>,
        outboundLabel: String,
        returnLabel: String,
        unassignedLabel: String,
        carLabel: (Int) -> String,
    ): ShareablePlan {
        val cars = plan.drivers.mapIndexed { index, driver ->
            driver.id to "${carLabel(index + 1)} · ${initials(driver.name)}"
        }.toMap()
        val rows = mutableMapOf<Long?, MutableList<String>>()
        fun addRow(driverId: Long?, name: String, leg: String, seats: Long, area: String?) {
            val legLabel = if (leg == "return") returnLabel else outboundLabel
            val areaLabel = if (area.isNullOrBlank()) "" else " · $area"
            val car = driverId?.takeIf { it in cars }
            rows.getOrPut(car) { mutableListOf() }.add("[$legLabel] ${initials(name)} ($seats)$areaLabel")
        }
        for (ride in plan.rides) {
            addRow(assign[ride.id], ride.passenger.name, ride.leg, ride.seats, ride.area.name)
        }
        for (visitor in visitors) {
            if (visitor.draftOp != "delete") {
                addRow(visitor.driverId, visitor.name, visitor.leg, visitor.seats, visitor.areaName)
            }
        }
        val groups = buildList {
            for ((driverId, label) in cars) {
                rows[driverId]?.let { add(Group(label, it)) }
            }
            rows[null]?.let { add(Group(unassignedLabel, it)) }
        }
        return ShareablePlan(plan.event.title, KlTime.display(plan.event.startsAt), groups)
    }

    suspend fun exportAndCreateShareUri(
        context: Context,
        plan: PlanDataDto,
        assign: Map<Long, Long?>,
        visitors: List<EffectiveVisitor>,
        outboundLabel: String,
        returnLabel: String,
        unassignedLabel: String,
    ): Uri = withContext(Dispatchers.Default) {
        val board = shareablePlan(plan, assign, visitors, outboundLabel, returnLabel, unassignedLabel) { number ->
            context.getString(R.string.plan_export_car_number, number)
        }
        val bmp = render(board)
        try {
            withContext(Dispatchers.IO) {
                val dir = File(context.cacheDir, "shared_plans").apply { mkdirs() }
                val outFile = File(dir, "plan-${plan.event.id}.png")
                FileOutputStream(outFile).use { stream ->
                    bmp.compress(Bitmap.CompressFormat.PNG, 95, stream)
                }
                FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", outFile)
            }
        } finally {
            bmp.recycle()
        }
    }

    private fun render(board: ShareablePlan): Bitmap {
        val width = 1080
        val pad = 44f
        val lineH = 38f
        val cardGap = 24f

        // Measure total height before allocating bitmap.
        var estHeight = 200f
        for (group in board.groups) {
            estHeight += 96f + group.rows.size * lineH + cardGap
        }
        val height = estHeight.toInt().coerceIn(520, 6400)

        val bmp = createBitmap(width, height)
        val canvas = Canvas(bmp)
        canvas.drawColor(0xFFF6F7FB.toInt())

        val titlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = 0xFF0F172A.toInt()
            textSize = 42f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
        val subPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = 0xFF475569.toInt()
            textSize = 26f
        }
        val cardFill = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = 0xFFFFFFFF.toInt()
            style = Paint.Style.FILL
        }
        val cardStroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = 0xFFE2E8F0.toInt()
            style = Paint.Style.STROKE
            strokeWidth = 2f
        }
        val hdrPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = 0xFF1E40AF.toInt()
            textSize = 30f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
        val rowPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = 0xFF1E293B.toInt()
            textSize = 25f
        }
        val maxTextW = width - pad * 2f - 48f

        fun drawEllipsized(text: String, x: Float, baselineY: Float, paint: Paint) {
            val count = paint.breakText(text, true, maxTextW, null)
            val drawn = if (count >= text.length) {
                text
            } else {
                val fit = paint.breakText(text, true, (maxTextW - paint.measureText("…")).coerceAtLeast(16f), null)
                text.take(fit.coerceAtLeast(1)) + "…"
            }
            canvas.drawText(drawn, x, baselineY, paint)
        }

        var y = 64f
        drawEllipsized(board.title, pad, y, titlePaint)
        y += 42f
        drawEllipsized(board.date, pad, y, subPaint)
        y += 38f

        for (group in board.groups) {
            val boxTop = y
            val boxH = 68f + group.rows.size * lineH + 16f
            val rect = RectF(pad, boxTop, width - pad, boxTop + boxH)
            canvas.drawRoundRect(rect, 18f, 18f, cardFill)
            canvas.drawRoundRect(rect, 18f, 18f, cardStroke)
            drawEllipsized(group.header, pad + 24f, boxTop + 44f, hdrPaint)
            var ry = boxTop + 82f
            for (line in group.rows) {
                drawEllipsized(line, pad + 24f, ry, rowPaint)
                ry += lineH
            }
            y += boxH + cardGap
        }

        return bmp
    }

    fun launchShareIntent(context: Context, uri: Uri, title: String): Boolean {
        val intent = Intent(Intent.ACTION_SEND).apply {
            type = "image/png"
            putExtra(Intent.EXTRA_STREAM, uri)
            putExtra(Intent.EXTRA_SUBJECT, title)
            clipData = ClipData.newRawUri(title, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        val chooser = Intent.createChooser(intent, title).apply {
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            if (context !is android.app.Activity) {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
        }
        return try {
            context.startActivity(chooser)
            true
        } catch (_: ActivityNotFoundException) {
            false
        }
    }
}
