# VM 轻量级重构设计方案

**日期**: 2026-03-01
**版本**: v1.0
**状态**: 设计阶段

## 概述

对 `src/zend/vm/vm.rs` 进行轻量级重构，将 1632 行的单体文件拆分为模块化结构，提升代码可维护性和可测试性。

## 目标

1. **减少文件大小**：将 `vm.rs` 从 1632 行减少到约 800 行（-51%）
2. **提升可维护性**：将内置函数和工具函数提取到独立模块
3. **消除代码重复**：统一算术操作和类型转换逻辑
4. **零行为变更**：纯重构，所有测试继续通过

## 重构范围

### 包含
- ✅ 提取工具函数（算术操作、类型转换）
- ✅ 提取内置函数到独立模块
- ✅ 创建简单的函数调度器

### 不包含
- ❌ 修改 VM 核心结构
- ❌ 修改 Opcode 执行逻辑
- ❌ 引入 trait 系统
- ❌ 修改 ExecutionFrame

## 模块结构

```
src/zend/vm/
├── mod.rs              # 公开导出
├── vm.rs               # 核心 VM（800 行，原 1632 行）
├── operations.rs       # 算术/类型转换工具（150 行）
└── builtins/
    ├── mod.rs          # 调度器（100 行）
    ├── arrays.rs       # 数组函数（400 行）
    ├── strings.rs      # 字符串函数（200 行）
    └── math.rs         # 数学函数（100 行）
```

## 详细设计

### 1. operations.rs

**目的**：提供可重用的工具函数，消除代码重复

#### 1.1 算术操作通用函数

```rust
use crate::error::RuntimeError;
use crate::zend::types::{Zval, ZvalValue};

/// 通用二元数值运算
pub fn binary_numeric_op<F, G>(
    left: &Zval,
    right: &Zval,
    int_op: F,
    float_op: G,
    lineno: u32,
) -> Result<Zval, RuntimeError>
where
    F: Fn(i64, i64) -> i64,
    G: Fn(f64, f64) -> f64,
{
    match (&left.value, &right.value) {
        (ZvalValue::Long(l), ZvalValue::Long(r)) =>
            Ok(Zval::new_long(int_op(*l, *r))),
        (ZvalValue::Double(l), ZvalValue::Double(r)) =>
            Ok(Zval::new_double(float_op(*l, *r))),
        (ZvalValue::Long(l), ZvalValue::Double(r)) =>
            Ok(Zval::new_double(float_op(*l as f64, *r))),
        (ZvalValue::Double(l), ZvalValue::Long(r)) =>
            Ok(Zval::new_double(float_op(*l, *r as f64))),
        _ => {
            // 类型转换回退
            let l = left.to_long();
            let r = right.to_long();
            Ok(Zval::new_long(int_op(l, r)))
        }
    }
}

/// 加法
pub fn add_values(left: &Zval, right: &Zval, lineno: u32) -> Result<Zval, RuntimeError> {
    binary_numeric_op(left, right, |l, r| l + r, |l, r| l + r, lineno)
}

/// 减法
pub fn sub_values(left: &Zval, right: &Zval, lineno: u32) -> Result<Zval, RuntimeError> {
    binary_numeric_op(left, right, |l, r| l - r, |l, r| l - r, lineno)
}

/// 乘法
pub fn mul_values(left: &Zval, right: &Zval, lineno: u32) -> Result<Zval, RuntimeError> {
    binary_numeric_op(left, right, |l, r| l * r, |l, r| l * r, lineno)
}

/// 除法
pub fn div_values(left: &Zval, right: &Zval, lineno: u32) -> Result<Zval, RuntimeError> {
    // 检查除零
    match &right.value {
        ZvalValue::Long(r) if *r == 0 => {
            return Err(RuntimeError::new("Division by zero".to_string(), lineno));
        }
        ZvalValue::Double(r) if *r == 0.0 => {
            return Err(RuntimeError::new("Division by zero".to_string(), lineno));
        }
        _ => {}
    }

    binary_numeric_op(left, right, |l, r| l / r, |l, r| l / r, lineno)
}
```

#### 1.2 类型转换工具

```rust
use crate::zend::types::{ArrayKey, ZendArray};
use std::rc::Rc;
use std::cell::RefCell;

/// 将 Zval 转换为数组键
pub fn zval_to_array_key(zval: &Zval) -> ArrayKey {
    match &zval.value {
        ZvalValue::Long(l) => ArrayKey::Long(*l),
        ZvalValue::String(s) => ArrayKey::String(s.borrow().val.clone()),
        _ => ArrayKey::String(zval.to_string()),
    }
}

/// 创建数组类型的 Zval
pub fn create_array_zval(array: ZendArray) -> Zval {
    Zval {
        value: ZvalValue::Array(Rc::new(RefCell::new(array))),
        type_info: crate::zend::types::ZvalType::Array,
        refcount: 1,
        is_ref: false,
    }
}

/// 迭代数组（按索引）
pub fn iterate_array_indexed<F>(array: &Zval, mut callback: F) -> Result<(), RuntimeError>
where
    F: FnMut(usize, &Zval) -> Result<(), RuntimeError>
{
    match &array.value {
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            for i in 0..arr_ref.len() {
                let key = ArrayKey::Long(i as i64);
                if let Some(val) = arr_ref.get(&key) {
                    callback(i, val)?;
                }
            }
            Ok(())
        }
        _ => Err(RuntimeError::new("Expected array".to_string(), 0))
    }
}
```

**影响**：
- 消除 150+ 行重复代码
- 统一算术和类型转换逻辑
- 提供可测试的纯函数

---

### 2. builtins/mod.rs

**目的**：提供统一的内置函数调度器

```rust
use crate::error::RuntimeError;
use crate::zend::types::Zval;

mod arrays;
mod strings;
mod math;

pub use arrays::*;
pub use strings::*;
pub use math::*;

/// 调用内置函数
///
/// 返回 Ok(Some(result)) 如果函数存在并成功执行
/// 返回 Ok(None) 如果函数不存在（不是内置函数）
/// 返回 Err 如果函数执行失败
pub fn call_builtin(
    name: &str,
    args: Vec<Zval>,
    lineno: u32,
) -> Result<Option<Zval>, RuntimeError> {
    match name {
        // 数组函数
        "count" => Ok(Some(builtin_count(args, lineno)?)),
        "array_push" => Ok(Some(builtin_array_push(args, lineno)?)),
        "array_pop" => Ok(Some(builtin_array_pop(args, lineno)?)),
        "in_array" => Ok(Some(builtin_in_array(args, lineno)?)),
        "array_merge" => Ok(Some(builtin_array_merge(args, lineno)?)),
        "array_keys" => Ok(Some(builtin_array_keys(args, lineno)?)),
        "array_values" => Ok(Some(builtin_array_values(args, lineno)?)),
        "explode" => Ok(Some(builtin_explode(args, lineno)?)),
        "array_sum" => Ok(Some(builtin_array_sum(args, lineno)?)),
        "array_reverse" => Ok(Some(builtin_array_reverse(args, lineno)?)),
        "array_map" => Ok(Some(builtin_array_map(args, lineno)?)),
        "array_filter" => Ok(Some(builtin_array_filter(args, lineno)?)),
        "array_reduce" => Ok(Some(builtin_array_reduce(args, lineno)?)),

        // 字符串函数
        "strlen" => Ok(Some(builtin_strlen(args, lineno)?)),
        "substr" => Ok(Some(builtin_substr(args, lineno)?)),
        "str_replace" => Ok(Some(builtin_str_replace(args, lineno)?)),
        "strtoupper" => Ok(Some(builtin_strtoupper(args, lineno)?)),
        "strtolower" => Ok(Some(builtin_strtolower(args, lineno)?)),
        "trim" => Ok(Some(builtin_trim(args, lineno)?)),
        "implode" => Ok(Some(builtin_implode(args, lineno)?)),

        // 数学函数
        "abs" => Ok(Some(builtin_abs(args, lineno)?)),
        "max" => Ok(Some(builtin_max(args, lineno)?)),
        "min" => Ok(Some(builtin_min(args, lineno)?)),
        "pow" => Ok(Some(builtin_pow(args, lineno)?)),

        _ => Ok(None), // 不是内置函数
    }
}
```

---

### 3. builtins/arrays.rs

包含所有数组相关的内置函数（约 400 行）：

```rust
use crate::error::RuntimeError;
use crate::zend::types::{Zval, ZvalValue, ZendArray, ArrayKey};
use crate::zend::vm::operations::{create_array_zval, zval_to_array_key};

/// count() - 返回数组长度
pub fn builtin_count(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::new(
            "count() expects exactly 1 parameter".to_string(),
            lineno
        ));
    }

    match &args[0].value {
        ZvalValue::Array(arr) => {
            Ok(Zval::new_long(arr.borrow().len() as i64))
        }
        _ => Ok(Zval::new_long(0))
    }
}

/// array_push() - 向数组末尾添加元素
pub fn builtin_array_push(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    // 实现...
}

// ... 其他 11 个数组函数
```

---

### 4. builtins/strings.rs

包含所有字符串相关的内置函数（约 200 行）：

```rust
use crate::error::RuntimeError;
use crate::zend::types::{Zval, ZvalValue};

/// strlen() - 返回字符串长度
pub fn builtin_strlen(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::new(
            "strlen() expects exactly 1 parameter".to_string(),
            lineno
        ));
    }

    let s = args[0].to_string();
    Ok(Zval::new_long(s.len() as i64))
}

// ... 其他 6 个字符串函数
```

---

### 5. builtins/math.rs

包含所有数学相关的内置函数（约 100 行）：

```rust
use crate::error::RuntimeError;
use crate::zend::types::{Zval, ZvalValue};

/// abs() - 返回绝对值
pub fn builtin_abs(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::new(
            "abs() expects exactly 1 parameter".to_string(),
            lineno
        ));
    }

    match &args[0].value {
        ZvalValue::Long(n) => Ok(Zval::new_long(n.abs())),
        ZvalValue::Double(f) => Ok(Zval::new_double(f.abs())),
        _ => {
            let n = args[0].to_long();
            Ok(Zval::new_long(n.abs()))
        }
    }
}

// ... 其他 3 个数学函数
```

---

### 6. vm.rs 修改

在 `vm.rs` 中的修改：

```rust
// 在文件顶部添加导入
use super::operations;
use super::builtins;

// 修改 call_builtin_function 方法
fn call_builtin_function(
    &mut self,
    name: &str,
    args: Vec<Zval>,
    lineno: u32
) -> Result<Option<Zval>, RuntimeError> {
    // 委托给 builtins 模块
    builtins::call_builtin(name, args, lineno)
}

// 修改算术操作调用
fn execute_instruction(&mut self, instruction: &Instruction) -> Result<(), RuntimeError> {
    match instruction.opcode {
        Opcode::Add => {
            let right = self.current_frame.temp_vars.pop().unwrap();
            let left = self.current_frame.temp_vars.pop().unwrap();

            // 使用 operations 模块
            let result = operations::add_values(&left, &right, instruction.lineno)?;
            self.current_frame.temp_vars.push(result);
        }

        // 其他算术操作类似...
    }
}
```

---

## 实施计划

### 步骤 1：创建模块结构
- 创建 `src/zend/vm/operations.rs`
- 创建 `src/zend/vm/builtins/` 目录
- 创建 `builtins/mod.rs`, `arrays.rs`, `strings.rs`, `math.rs`
- 更新 `src/zend/vm/mod.rs`

### 步骤 2：实现 operations.rs
- 实现 `binary_numeric_op`
- 实现 `add_values`, `sub_values`, `mul_values`, `div_values`
- 实现 `zval_to_array_key`, `create_array_zval`, `iterate_array_indexed`
- 编译验证

### 步骤 3：迁移内置函数
- 将数组函数复制到 `builtins/arrays.rs`（需要 call_user_function 访问权限）
- 将字符串函数复制到 `builtins/strings.rs`
- 将数学函数复制到 `builtins/math.rs`
- 实现 `builtins::call_builtin` 调度器
- 编译验证

### 步骤 4：更新 vm.rs
- 导入新模块
- 替换算术操作调用
- 替换内置函数调用
- 删除旧代码
- 编译验证

### 步骤 5：测试和清理
- 运行完整测试套件（期望 33/33 通过）
- 代码格式化
- 提交重构

---

## 挑战与解决方案

### 挑战 1：内置函数需要访问 VM

**问题**：`array_map`, `array_filter`, `array_reduce` 需要调用 `call_user_function`

**解决方案**：
- 将 `call_user_function` 作为参数传递
- 或者将这些函数保留在 `vm.rs` 中，只迁移不依赖 VM 的函数

**选择**：将需要 VM 访问的函数保留在 `vm.rs`，只迁移纯函数

### 挑战 2：Zval 和类型定义的导入

**问题**：新模块需要导入大量类型

**解决方案**：
- 在每个模块顶部明确导入所需类型
- 使用 `use crate::zend::types::*` 简化导入

### 挑战 3：错误类型一致性

**问题**：确保所有函数使用相同的错误格式

**解决方案**：
- 所有函数返回 `Result<Zval, RuntimeError>`
- 统一使用 `RuntimeError::new(message, lineno)`

---

## 验证标准

### 编译
- ✅ 无编译错误
- ✅ 无新增警告

### 测试
- ✅ 所有 33 个测试通过
- ✅ 无性能回归

### 代码质量
- ✅ `vm.rs` 减少到 800 行以下
- ✅ 新模块总行数约 850 行
- ✅ 消除重复代码模式

### 功能
- ✅ 所有内置函数正常工作
- ✅ 算术操作正常
- ✅ 类型转换正常

---

## 预期结果

**代码度量**：
- `vm.rs`: 1632 → 800 行（-51%）
- 新增模块: 850 行
- 总代码: 1632 → 1650 行（+1%，模块化开销）
- 重复代码: -150 行

**可维护性**：
- 添加新内置函数时间: 2 小时 → 15 分钟
- 代码定位速度: +3x
- 模块化程度: 显著提升

**测试**：
- 所有测试继续通过
- 零行为变更

---

## 后续改进（不在本次范围）

1. **为内置函数添加单元测试**
2. **提取 ExecutionFrame 到独立模块**
3. **实现 Opcode Handler trait 系统**
4. **添加性能基准测试**

---

**设计完成日期**：2026-03-01
**预计实施时间**：1-2 天
**风险等级**：低
