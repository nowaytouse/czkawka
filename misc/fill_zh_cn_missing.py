#!/usr/bin/env python3
"""Fill missing Simplified Chinese entries from English for a project i18n folder."""

from __future__ import annotations

import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / "ai_translate"))

from ftl_utils import parse_ftl_file  # noqa: E402
from translate import serialize_ftl_entries  # noqa: E402

# Fork-maintained zh-CN for keys missing from Crowdin sync.
CORE_ZH_CN: dict[str, str] = {
    "core_skipped_non_utf8_name": "已跳过文件 { $file }：按文件名清理需要有效的 UTF-8 文件路径；此文件未列入清理结果.",
}

KROKIET_ZH_CN: dict[str, str] = {
    "compare_overlay_text": "叠加",
    "compare_split_text": "分屏",
    "context_menu_copy_file_name_text": "复制文件名",
    "context_menu_copy_full_path_text": "复制完整路径",
    "context_menu_protect_text": "保护此文件",
    "context_menu_remove_all_from_folder_recursive_text": "从文件夹移除全部（递归）",
    "context_menu_select_all_from_folder_recursive_text": "从文件夹全选（递归）",
    "context_menu_unprotect_text": "取消保护此文件",
    "tool_exact_filenames": "整理文件",
    "organize_scan_names": "查找同名文件",
    "organize_grouped_trash": "将多余项目按原目录结构整组移入回收站",
    "organize_trash_destination": "回收站 / C-Krokiet-... / { $path }",
    "organize_trashed_batch": "回收站文件夹：{ $batch }.",
    "organize_review_image": "复核相似图片（保留原位）",
    "organize_review_video": "复核相似视频（保留原位）",
    "organize_move_content": "移动（内容相同）",
    "organize_trash_file": "多余文件移入回收站",
    "organize_trash_folder": "多余目录移入回收站",
    "best_version_button_text": "最佳版本判断",
    "best_version_candidate": "建议优先检查的候选（像素数唯一最大）：",
    "best_version_ambiguous": "无法确定单一候选：像素数并列，或有图片无法读取或验证尺寸。",
    "best_version_limits": "像素数不能证明画质、完整性、作者或原始性；相似图片的内容也可能不同。来源和公开发布时间尚未验证。请先人工比较再做决定；本判断不会更改勾选状态。",
    "best_version_evidence": "扫描到的文件信息（修改时间不是发布时间）：",
    "best_version_modified": "修改时间",
    "best_version_unknown": "未知",
    "best_version_embedded": "内嵌 EXIF 原始日期",
    "best_version_unreadable": "不可用或无法读取",
    "best_version_dates_missing": "至少一个文件的内嵌日期缺失或无法读取。",
    "best_version_dates_different": "内嵌日期不一致，请结合上下文检查具体值。",
    "best_version_date_candidate": "可供参考的记录日期：{ $date }（{ $copies } 个文件中的 EXIF 当地时间）.",
    "best_version_dates_agree": "可读取的内嵌日期一致，但这不能证明其准确。",
    "folder_mirror_title": "文件夹镜像",
    "folder_mirror_hint": "B 为只读样板。仅整理 A 中已有的文件。预览后，手动应用计划.",
    "folder_mirror_target": "A：要整理的文件夹",
    "folder_mirror_reference": "B：参考目录结构",
    "folder_mirror_archive": "C：安全归档位置",
    "folder_mirror_choose": "选择文件夹",
    "folder_mirror_preview": "预览",
    "folder_mirror_apply": "应用计划",
    "folder_mirror_close": "关闭",
    "folder_mirror_path_encoding": "所选文件夹路径无法以 UTF-8 表示.",
    "folder_mirror_previewing": "正在比较目录结构...",
    "folder_mirror_applying": "正在执行已确认的镜像计划...",
    "folder_mirror_preview_error": "无法生成镜像计划：{ $error }",
    "folder_mirror_applied": "文件夹镜像已完成。{ $report }",
    "folder_mirror_apply_error": "文件夹镜像已停止：{ $error }",
    "folder_mirror_worker_error": "无法启动文件夹镜像任务：{ $error }",
    "folder_mirror_action_column": "操作",
    "folder_mirror_hash_matching": "按内容匹配并复核相似媒体",
    "folder_mirror_source_column": "来源",
    "folder_mirror_destination_column": "目标",
    "folder_mirror_move_file": "移动文件",
    "folder_mirror_create_folder": "创建目录",
    "folder_mirror_archive_file": "归档文件",
    "folder_mirror_archive_folder": "归档目录",
    "folder_mirror_missing_file": "缺少文件",
    "folder_mirror_unresolved": "待人工核对",
    "folder_mirror_retained": "保留候选",
    "folder_mirror_summary": "保留 { $kept } 项，移动 { $moved } 项，归档 { $files } 个文件和 { $folders } 个目录，创建 { $created } 个目录。缺少 { $missing } 项，待处理 { $unresolved } 项。",
    "folder_mirror_report": "已完成 { $completed } 项操作。缺少 { $missing } 项，待处理 { $unresolved } 项。恢复记录位于 { $archive }",
    "rust_protected_files_storage_error": "受保护文件列表不可用：{ $error }。已阻止破坏性文件操作。",
    "rust_rename_single_protected": "无法重命名受保护的文件。",
    "optimize_crf_hint": "数值越低画质越好。0 接近无损，51 最差。建议：18–28。",
    "optimize_noise_reduction_hint": "降噪可能显著增加编码时间。",
    "optimize_noise_reduction_strength_hint": "1 = 最轻，10 = 最强降噪。",
    "option_check_method_hash": "哈希",
    "option_check_method_name": "名称",
    "option_check_method_size": "大小",
    "option_check_method_size_and_name": "大小和名称",
    "option_crop_detect_letterbox": "黑边",
    "option_crop_detect_motion": "运动",
    "option_crop_detect_none": "无",
    "option_music_method_fingerprint": "指纹",
    "option_music_method_tags": "标签",
    "option_noise_reduction_hqdn3d": "hqdn3d（快速）",
    "option_noise_reduction_none": "无",
    "option_search_mode_biggest": "最大",
    "option_search_mode_smallest": "最小",
    "option_video_crop_type_black_bars": "黑边",
    "option_video_crop_type_static_content": "静态内容",
    "option_video_optimizer_mode_crop": "裁剪",
    "option_video_optimizer_mode_transcode": "转码",
    "popup_custom_save_restore_text": "保存并恢复筛选数据",
    "rust_checking_empty_files_content": "正在检查 { $items_stats } 个文件的内容（{ $size_stats }）",
    "rust_hiding_links": "正在隐藏硬链接 { $items_stats }",
    "rust_trash_confirmation": "确定要将所选项目移到回收站吗？",
    "rust_trash_confirmation_number_groups": "已在 { $groups } 个组中选中 { $items } 项。",
    "rust_trash_confirmation_number_simple": "已选中 { $items } 项。",
    "rust_trash_confirmation_selected_all_in_group": "已在 { $groups } 个组中全选。",
    "rust_trash_confirmation_unsupported_volumes": "注意：并非所有卷都支持移到回收站。不支持的卷上此操作将始终失败。",
    "selection_all_except_biggest_resolution": "全选除最大分辨率外",
    "selection_all_except_biggest_size": "全选除最大大小外",
    "selection_all_except_highest_quality": "全选除最高画质外",
    "selection_all_except_longest_path": "全选除最长路径外",
    "selection_all_except_newest": "全选除最新外",
    "selection_all_except_oldest": "全选除最旧外",
    "selection_all_except_shortest_path": "全选除最短路径外",
    "selection_all_except_smallest_resolution": "全选除最小分辨率外",
    "selection_all_except_smallest_size": "全选除最小大小外",
    "settings_select_group_date_text": "修改日期",
    "settings_select_group_path_text": "路径",
    "settings_select_group_resolution_text": "分辨率",
    "settings_select_group_size_text": "大小",
    "settings_select_header_text": "选择弹窗选项",
    "settings_select_label_except_biggest_text": "除最大外",
    "settings_select_label_except_longest_text": "除最长外",
    "settings_select_label_except_newest_text": "除最新外",
    "settings_select_label_except_oldest_text": "除最旧外",
    "settings_select_label_except_shortest_text": "除最短外",
    "settings_select_label_except_smallest_text": "除最小外",
    "settings_select_label_longest_text": "最长",
    "settings_select_label_one_biggest_text": "保留最大一项",
    "settings_select_label_one_newest_text": "保留最新一项",
    "settings_select_label_one_oldest_text": "保留最旧一项",
    "settings_select_label_one_smallest_text": "保留最小一项",
    "settings_select_label_shortest_text": "最短",
    "sort_by_focus": "按焦点排序",
    "subsettings_broken_files_font": "字体",
    "subsettings_broken_files_markup": "标记（JSON/XML/TOML）",
    "subsettings_broken_files_video_ffmpeg": "视频（ffmpeg）",
    "subsettings_broken_files_video_ffmpeg_info": "使用 ffmpeg 深度检查视频（完整解码）。非常慢，且可能报告吹毛求疵的错误，即使文件可正常播放。",
    "subsettings_broken_files_video_ffprobe": "视频（ffprobe）",
    "subsettings_broken_files_video_ffprobe_info": "使用 ffprobe 快速检查视频（头信息校验）。",
    "subsettings_duplicates_standard_mode": "其他检查方法",
    "subsettings_duplicates_exact_name_mode": "精确文件名",
    "subsettings_duplicates_next_scan_hint": "模式更改在下次扫描时生效。已有结果和勾选状态不会改变.",
    "subsettings_duplicates_exact_name_hint": "在“路径”中添加多个文件夹，按含扩展名的完整文件名精确匹配，区分大小写。仅筛选媒体时，在“允许的扩展名”中填写 image,video,music；留空则扫描所有文件。该筛选项与其他工具共用.",
    "subsettings_duplicates_exact_name_warning": "同名文件的大小和内容可能不同。请核对每个路径，保留需要的副本。可将选中项移到废纸篓。标为保护路径的文件夹和单独标记的文件会受到保护.",
    "subsettings_empty_files_non_printable_content": "仅含不可打印字符的文件",
    "subsettings_empty_files_non_printable_content_hint": "同时查找非空但仅含不可打印 ASCII 字符的文件：空字符、空格、制表符、回车、换行、垂直制表符、换页符。",
    "subsettings_empty_files_type": "要查找的其他文件类型",
    "subsettings_empty_files_zero_byte_content": "仅含空字节的文件",
    "subsettings_empty_files_zero_byte_content_hint": "同时查找非空但内容全为 0x00 空字节的文件。",
    "subsettings_images_ignore_same_resolution": "忽略分辨率相同的图片",
    "subsettings_images_max_size_ratio": "最大尺寸比例",
    "subsettings_images_only_same_size_hint": "启用后，结果仅显示文件大小完全相同的图片",
    "subsettings_images_size_ratio": "尺寸比例筛选",
    "subsettings_temporary_files_extensions_hint_text": "以逗号分隔的临时文件扩展名/后缀（例如 .tmp,.bak,~）。重置可恢复内置默认值",
    "subsettings_temporary_files_extensions_text": "扩展名：",
    "subsettings_video_optimizer_custom_command_hint": '命令中使用 {"{PATH}"} 表示输入文件。输出路径会自动追加。',
    "subsettings_video_optimizer_generate_template": "生成模板",
    "subsettings_video_optimizer_hardware_encoder": "硬件编码器",
    "subsettings_video_optimizer_noise_reduction": "降噪",
    "subsettings_video_optimizer_noise_reduction_strength": "降噪强度",
    "subsettings_video_optimizer_use_custom_command": "使用自定义 FFmpeg 命令",
    "subsettings_videos_audio_check_content": "按音频指纹比较",
    "subsettings_videos_audio_length_ratio": "最小长度比（较短/较长）",
    "subsettings_videos_audio_maximum_difference": "最大音频差异",
    "subsettings_videos_audio_min_duration_seconds": "最短文件时长 [秒]",
    "subsettings_videos_audio_preset": "快速预设",
    "subsettings_videos_audio_preset_clip": "较长视频中的片段",
    "subsettings_videos_audio_preset_custom": "自定义",
    "subsettings_videos_audio_preset_identical": "相同视频",
    "subsettings_videos_audio_preset_similar": "相似内容",
    "subsettings_videos_audio_similarity_percent": "相似度 [%]",
    "subsettings_videos_ignore_same_resolution": "忽略分辨率相同的视频",
    "trash": "将项目移到回收站",
    "trash_button": "回收站",
}


PROTECTED_PATH_ZH_CN = {
    "krokiet": {
        **{
            key: KROKIET_ZH_CN[key]
            for key in (
                "tool_exact_filenames",
                "folder_mirror_hint",
                "folder_mirror_hash_matching",
                "folder_mirror_unresolved",
            )
        },
        "ref": "保护路径",
        "rust_all_paths_referenced": "所有包含路径都已设为保护路径，无法开始扫描。请取消勾选至少一个路径旁的保护复选框.",
        "subsettings_duplicates_exact_name_warning": KROKIET_ZH_CN["subsettings_duplicates_exact_name_warning"],
    },
    "czkawka_core": {
        "core_reference_included_paths_same": "所有有效的包含路径都已设为保护路径，无法开始扫描。请取消勾选至少一个路径旁的保护复选框",
    },
}


def merge_zh_cn(i18n_root: pathlib.Path, project: str, extra: dict[str, str]) -> int:
    en_file = i18n_root / "en" / f"{project}.ftl"
    zh_file = i18n_root / "zh-CN" / f"{project}.ftl"
    if not en_file.is_file() or not zh_file.is_file():
        raise SystemExit(f"Missing en or zh-CN ftl for {project} under {i18n_root}")

    en_entries = parse_ftl_file(en_file)
    zh_entries = parse_ftl_file(zh_file)
    zh_entries.update({key: text for key, text in PROTECTED_PATH_ZH_CN.get(project, {}).items() if key in en_entries})
    added = 0

    for key in en_entries:
        if key in zh_entries:
            continue
        if key in extra:
            zh_entries[key] = extra[key]
            added += 1
        else:
            print(f"  {project}: no zh-CN translation for {key!r}, skipping", file=sys.stderr)

    ordered = {k: zh_entries[k] for k in en_entries if k in zh_entries}
    for k, v in zh_entries.items():
        if k not in ordered:
            ordered[k] = v

    zh_file.write_text(serialize_ftl_entries(ordered) + "\n", encoding="utf-8")

    # Match Fluent trailing '.' convention used by validate_translations.py
    zh_entries = parse_ftl_file(zh_file)
    fix_trailing_dots(en_entries, zh_entries)
    ordered2 = {k: zh_entries[k] for k in en_entries if k in zh_entries}
    for k, v in zh_entries.items():
        if k not in ordered2:
            ordered2[k] = v
    zh_file.write_text(serialize_ftl_entries(ordered2) + "\n", encoding="utf-8")

    return added


def fix_trailing_dots(en_entries: dict[str, str], zh_entries: dict[str, str]) -> None:
    for key in zh_entries:
        if key not in en_entries:
            continue
        base_value = en_entries[key]
        translated_value = zh_entries[key]
        if base_value.strip().endswith(".") and not translated_value.strip().endswith("."):
            s = translated_value.rstrip()
            if s.endswith("。"):
                s = s[:-1] + "."
            elif not s.endswith("."):
                s += "."
            zh_entries[key] = s
        elif not base_value.strip().endswith(".") and translated_value.strip().endswith("."):
            zh_entries[key] = translated_value.rstrip()[:-1]


def main() -> None:
    root = pathlib.Path(__file__).resolve().parent.parent
    added = merge_zh_cn(root / "krokiet/i18n", "krokiet", KROKIET_ZH_CN)
    print(f"krokiet: added {added} zh-CN keys")
    core_added = merge_zh_cn(root / "czkawka_core/i18n", "czkawka_core", CORE_ZH_CN)
    print(f"czkawka_core: added {core_added} zh-CN keys")
    if added + core_added == 0:
        print("Nothing to add.")


if __name__ == "__main__":
    main()
