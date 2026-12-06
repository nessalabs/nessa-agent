output "region" {
  value       = var.region
  description = "Ec2Config.region"
}

output "sandbox_launch_template" {
  value       = aws_launch_template.sandbox.id
  description = "Ec2Config.launch_template"
}

output "sandbox_subnets" {
  value       = aws_subnet.private[*].id
  description = "Ec2Config.subnets"
}

output "gateway_address" {
  value       = aws_eip.gateway.public_ip
  description = "Point the public origin's DNS record here."
}

output "gateway_private_address" {
  value       = aws_instance.gateway.private_ip
  description = "What sandbox runners dial."
}

output "gateway_role" {
  value = aws_iam_role.gateway.arn
}

output "blob_bucket" {
  value = aws_s3_bucket.blobs.bucket
}

output "blob_prefix" {
  value = "d_${var.deployment}/"
}

output "cell_key" {
  value = aws_kms_key.cell.arn
}

output "database_endpoint" {
  value = aws_db_instance.store.endpoint
}

output "database_password_secret" {
  value = one(aws_db_instance.store.master_user_secret[*].secret_arn)
}
