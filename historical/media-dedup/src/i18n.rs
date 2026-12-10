pub struct I18n {
    lang: Lang,
}

#[derive(Clone, Copy)]
pub enum Lang {
    En,
    Zh,
}

impl I18n {
    pub fn new(lang: Lang) -> Self {
        Self { lang }
    }
    
    pub fn t(&self, key: &str) -> &'static str {
        match self.lang {
            Lang::En => match key {
                "similar_images" => "Similar Images",
                "exact_duplicates" => "Exact Duplicates",
                "scan_mode" => "Scan Mode:",
                "hash_algorithm" => "Hash Algorithm:",
                "hash_size" => "Hash Size",
                "max_distance" => "Similarity Threshold",
                "size_ratio" => "Size Ratio",
                "scan" => "Scan",
                "scan_paths" => "Scan Paths:",
                "reference_paths" => "Reference Paths:",
                "add_path" => "Add",
                "add_ref_path" => "Add Ref",
                "clear_paths" => "Clear",
                "move_to_path" => "Move To:",
                "ignore_same_size" => "Ignore Same Size",
                "file_list" => "File List:",
                "total_files" => "Total:",
                "selected_files" => "Selected:",
                "select_all" => "Select All",
                "deselect_all" => "Deselect All",
                "protect_file" => "Protect Selected",
                "unprotect_file" => "Unprotect Selected",
                "delete_file" => "Delete Selected",
                "move_file" => "Move Selected",
                "preview" => "Preview",
                "file" => "File:",
                "size" => "Size:",
                "no_preview" => "No preview available",
                _ => "",
            },
            Lang::Zh => match key {
                "similar_images" => "相似图片",
                "exact_duplicates" => "精确重复",
                "scan_mode" => "扫描模式:",
                "hash_algorithm" => "哈希算法:",
                "hash_size" => "哈希大小",
                "max_distance" => "相似度阈值",
                "size_ratio" => "文件比率",
                "scan" => "扫描",
                "scan_paths" => "扫描路径:",
                "reference_paths" => "参考路径:",
                "add_path" => "添加",
                "add_ref_path" => "添加参考",
                "clear_paths" => "清空",
                "move_to_path" => "移动到:",
                "ignore_same_size" => "忽略相同大小",
                "file_list" => "文件列表:",
                "total_files" => "总计:",
                "selected_files" => "已选:",
                "select_all" => "全选",
                "deselect_all" => "取消全选",
                "protect_file" => "保护选中文件",
                "unprotect_file" => "取消保护",
                "delete_file" => "删除选中文件",
                "move_file" => "移动选中文件",
                "preview" => "预览",
                "file" => "文件:",
                "size" => "大小:",
                "no_preview" => "无预览",
                _ => "",
            },
        }
    }
}
