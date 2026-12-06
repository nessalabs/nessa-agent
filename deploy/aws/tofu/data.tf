resource "aws_kms_key" "cell" {
  description             = "The ${local.name} cell key: blobs at rest and the cell's wrapped secrets."
  enable_key_rotation     = true
  deletion_window_in_days = 30
}

resource "aws_kms_alias" "cell" {
  name          = "alias/${local.name}-cell"
  target_key_id = aws_kms_key.cell.key_id
}

resource "aws_s3_bucket" "blobs" {
  bucket = "${local.name}-blobs-${local.account}"
}

resource "aws_s3_bucket_public_access_block" "blobs" {
  bucket                  = aws_s3_bucket.blobs.id
  block_public_acls       = true
  block_public_policy     = true
  ignore_public_acls      = true
  restrict_public_buckets = true
}

resource "aws_s3_bucket_versioning" "blobs" {
  bucket = aws_s3_bucket.blobs.id

  versioning_configuration {
    status = "Enabled"
  }
}

resource "aws_s3_bucket_server_side_encryption_configuration" "blobs" {
  bucket = aws_s3_bucket.blobs.id

  rule {
    bucket_key_enabled = true

    apply_server_side_encryption_by_default {
      sse_algorithm     = "aws:kms"
      kms_master_key_id = aws_kms_key.cell.arn
    }
  }
}

resource "aws_s3_bucket_lifecycle_configuration" "blobs" {
  bucket = aws_s3_bucket.blobs.id

  rule {
    id     = "expire-old-versions"
    status = "Enabled"

    filter {}

    noncurrent_version_expiration {
      noncurrent_days = var.old_object_version_days
    }

    abort_incomplete_multipart_upload {
      days_after_initiation = 2
    }
  }
}

data "aws_iam_policy_document" "blobs" {
  statement {
    sid       = "TlsOnly"
    effect    = "Deny"
    actions   = ["s3:*"]
    resources = [aws_s3_bucket.blobs.arn, "${aws_s3_bucket.blobs.arn}/*"]

    principals {
      type        = "*"
      identifiers = ["*"]
    }

    condition {
      test     = "Bool"
      variable = "aws:SecureTransport"
      values   = ["false"]
    }
  }
}

resource "aws_s3_bucket_policy" "blobs" {
  bucket = aws_s3_bucket.blobs.id
  policy = data.aws_iam_policy_document.blobs.json
}

resource "aws_security_group" "database" {
  name        = "${local.name}-database"
  description = "Postgres, reached only by the gateway."
  vpc_id      = aws_vpc.cell.id
}

resource "aws_vpc_security_group_ingress_rule" "database_gateway" {
  security_group_id            = aws_security_group.database.id
  description                  = "The gateway"
  ip_protocol                  = "tcp"
  from_port                    = 5432
  to_port                      = 5432
  referenced_security_group_id = aws_security_group.gateway.id
}

resource "aws_db_subnet_group" "store" {
  name       = "${local.name}-store"
  subnet_ids = aws_subnet.private[*].id
}

resource "aws_db_parameter_group" "store" {
  name   = "${local.name}-store"
  family = "postgres17"

  parameter {
    name  = "rds.force_ssl"
    value = "1"
  }
}

resource "aws_db_instance" "store" {
  identifier                  = "${local.name}-store"
  engine                      = "postgres"
  engine_version              = "17"
  instance_class              = var.database_instance_class
  allocated_storage           = var.database_storage_gib
  storage_type                = "gp3"
  storage_encrypted           = true
  db_name                     = "nessa"
  username                    = "nessa"
  manage_master_user_password = true
  multi_az                    = var.database_multi_az
  db_subnet_group_name        = aws_db_subnet_group.store.name
  vpc_security_group_ids      = [aws_security_group.database.id]
  parameter_group_name        = aws_db_parameter_group.store.name
  publicly_accessible         = false
  backup_retention_period     = var.database_backup_days
  copy_tags_to_snapshot       = true
  deletion_protection         = true
  skip_final_snapshot         = false
  final_snapshot_identifier   = "${local.name}-store-final"
  auto_minor_version_upgrade  = true
}
